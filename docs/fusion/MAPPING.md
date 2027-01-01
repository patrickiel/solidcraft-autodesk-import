# Fusion to SolidCraft

The conversion rules for Fusion designs. The goal is Inventor's: the timeline as editable
history when it gives exactly the solids the file stores, otherwise those solids; first the
solids alone. In force: the command line writes a file as a design of its exact solids
("Writing a design"), the plugin opens a `.f3d` or `.f3z` as the same design
("The plugin's loop"), and the check opens both ("Checking the opened design",
"Checking the plugin"). A component whose design's timeline holds only sketches and
the extrudes, fillets, chamfers, holes and Combines that are read comes in as that history when it gives the solids stored for it
("History"); every other component as its exact solids. A rule is written here once
[FORMAT.md](FORMAT.md) holds the bytes it needs.

For measuring only: `autodesk2sc FILE --emit step -o DIR` writes, for each design of the file
(one in a `.f3d`, several in a `.f3z`: their files carry the design's number in front), the
closed bodies of each blob that holds bodies of the design as one STEP file (lengths in mm, 10
mm per unit as in Inventor) and names every body that is none. Which blobs and which bodies is
"A design's structure". It is not the import: the bodies of a blob are one file, and they are
not placed by their occurrences.

## A design's structure

`fusion_core::structure` reads it from the two streams of the design's segment
([FORMAT.md](FORMAT.md) "The design streams"); `autodesk2sc FILE --structure [-o DIR]` prints
it, a line for each component, occurrence, other design and loss (`structure.json` with `-o`).

- **The design's segment** is `Design1` or `FusionDesignSegmentType1` in the asset folder
  named `FusionAssetName...`, whether or not the folder's name carries `[Active]`: the mark
  names the asset that was open at the save, which is another one's (`Toolpath[Active]`,
  `Animation[Active]`, `Simulation Case[Active]`) in a design saved in another workspace
  ([FORMAT.md](FORMAT.md) "The asset folders"). Of two such folders the marked one is
  taken (no file has two). The `Design1` of any other asset folder is never read as the
  design. Structure, bodies and history of such a design follow the same rules as any other.

- **Components**: every component object, with its name. The root component is the one the
  root occurrence places.
- **Occurrences**: each with what it places (a component of the design, or the root component
  of another design), the component it is placed in (none: the root occurrence), its name
  when it has one of its own, and its transform as a 4x4 matrix by rows in mm (the file's
  translation times 10; the identity when the file flags it). The tree follows from the
  components: an occurrence is stored once, not for each path.
- **Which occurrences are in the design**: those the list of their parent component names.
  One it does not name was removed by the timeline and is not in the design; the reader
  says so (`removed`) when the timeline's items prove it ([FORMAT.md](FORMAT.md) "The
  timeline": no creation item of the occurrence that a timeline lists with clear flags is
  left after the Removes and put-backs that count). Unlisted and not proven so, it is
  `listed` false alone: 4 of 874 in the corpus.
- **Other designs** (a `.f3z`): the design an occurrence places is looked up among the
  members of the archive by its URN ([FORMAT.md](FORMAT.md) "Other designs"); the archive's
  root design is the one `Manifest.json` names.
- **Bodies** (`fusion_core::design_blobs`): for each component the bodies its blob with a
  history (`.smbh`) lists when it has one, else those its `.smb` lists; the blobs are those
  of the asset folder the design's segment lies in. A body a blob holds and no component
  lists is not a body of the design: it is not read and not counted as left out. In a
  `.smbh` a listed key is the body's identifier, in a `.smb` the keys count the blob's last
  bodies. A body lies where the blob's current model has it; no motion is applied to it.
  The box and the matrix its body object keeps are read (`Structure::boxes`, `box` in
  `structure.json`) and used for nothing: the matrix is a motion the blob's body already
  has, and the box is that of the moved body for one `.smbh` body in seven, so it is no
  check of a body's place ([FORMAT.md](FORMAT.md) "Bodies").

Losses, each with a count (`structure::Loss`); nothing of them is left out in silence:

| Code | What |
|---|---|
| `structure-unread` | no design segment in a `FusionAssetName` folder, or its streams are not read: no structure |
| `bodies-not-chosen` | the structure, a blob object or a blob's component is not read: the bodies are every body of the blobs with a history when the design has any, else of all its blobs (of every folder) |
| `blob-object-unread`, `blob-without-component` | why the bodies are not chosen |
| `blob-missing` | a blob that lists bodies of a component is not in the file (the check: a blob that cannot be read) |
| `blob-unnamed` | a blob of the design's folder that no component names: left out |
| `component-unnamed` | the name is not found; the component is kept |
| `occurrence-unread` | the occurrence is left out (most: the older forms of a reference into another design) |
| `occurrence-parent-unknown` | the component it is placed in is not found: left out |
| `occurrence-removed` | no loss: the list of the component it is placed in does not name it and the timeline removed it; kept and marked |
| `occurrence-unlisted` | kept and marked: its parent's list does not name it and the timeline does not say that it was removed (or a timeline is not read) |
| `occurrence-several-components` | it refers to several components: the last is taken |
| `other-design-unknown`, `other-design-unresolved` | the design an occurrence places is not in the stream's list, or not found in the file (every such occurrence of a lone `.f3d`) |
| `joints` | the joints, as-built joints, grounds, motion links and geometric relationships of the feature list, which are not imported: every occurrence stands where the file places it, held with the others by the rigid group. `degraded`, counted for the design and so the same whether its components come as history or as exact solids; a design without a feature list is not counted |
| `sheet-metal-rules` | the feature list's conversions to sheet metal: each body stays as it is, without its sheet metal rule and flat pattern. `degraded`, counted for the design as `joints` are |
| `root-occurrence` | the design has not exactly one root occurrence |
| `listed body is not in the blob` | a reason of the check: the blob has no body for a listed key |

## Writing a design

`autodesk2sc FILE.f3d|.f3z -o DIR [--no-run | --check-only] [--cache DIR]`
(`fusion_core::import`: `plan` makes the tree from the structures, `read` adds the bodies,
`Read::write` the document and the report through `autodesk_core::design::write`). Written:
`NAME.document.json`, one STEP file for each body, `NAME.report.json`, and `NAME.sc` when
SolidCraft opens the design.

- **The design** is the file's one design, or of a `.f3z` the design its `Manifest.json`
  names, with the member designs its occurrences place, as deep as they nest. A member
  nothing places is not read (`design-not-placed`, info).
- **Components**: one for each component object that a placed occurrence reaches from the
  root component, named as the file names it (`Component` without a name); the root
  component is the design's own, placed once at the identity, grounded. A member design's
  root component is the component its occurrence in the other design places.
- **Bodies**: for each placed component the bodies "A design's structure" gives it, each
  read on its own (`fusion_core::bodies_of`) and written as one STEP file (10 mm per unit)
  and one import feature of its component, named after the component (a body's own name is
  not read; SolidCraft numbers equal names: `Cube`, `Cube (2)`). A body is where its blob
  has it.
- **A tool a Combine used up is not in the design** (FORMAT.md "Combine"): a body that
  is the tool of a Combine of the feature list that does not keep its tools, and whose
  body record says it is gone, is left out though its blob lists and stores it, counted
  as `info` (`body-used-up`). A tool whose holder does not name one body record is not
  found and stays.
- **A body a join took in whole is not in the design** when the body that took it in still
  holds it as it was ("Bodies of a join or cut", rule 1), counted the same way
  (`body-used-up`); otherwise it stays, a solid beside the other, and the report names it
  (`body-joined-kept`), or the history of its component proves it surplus and it goes out.
- **A body moved into a new component is in that component only** (FORMAT.md
  "ComponentFromBodies"): a body that a ComponentFromBodies of the feature list names and
  whose body record says it is gone is left out of the component it was taken from,
  though that component's blob lists and stores it, counted as `info` (`body-moved`).
  The new component stores its own copy, which is placed by its occurrence.
- **A body a RemoveBody removed is not in the design** (FORMAT.md "RemoveBody"): a body that
  a RemoveBody of the feature list or of the timeline alone (a cut and paste makes one there:
  the pasted body is the design's) names and whose body record says it is gone is left out
  though its blob lists and stores it, counted as `info` (`body-removed-by-feature`). Where
  the record does not say so the body stays. Every body the timeline took out of a list
  (used up, moved, removed) still counts in it (`BlobList::left_out`): the keys of a blob
  without a history count its listed bodies, so without them the others would get each
  other's solids.
- **What the timeline removed is not in the design and is no loss** (owner's rule: nothing
  lost in silence, so it is counted, as `info`, and the report's `totals.removed` has it by
  code): an occurrence the reader marks `removed`; and what only such occurrences would
  place from the design's own component: components that hold bodies
  (`component-removed`), their bodies (`body-removed`) and the listed occurrences inside
  them (`occurrence-removed-with-component`). A component that would not be reached even
  with the removed occurrences placed stays a loss.
- **Occurrences**: one for each occurrence of a placed design that its parent's list names,
  in the component it is placed in, with its transform (by rows in the file, mm; the
  shared writer turns it into SolidCraft's and makes the rotation exactly orthonormal).
  Its name is its own, or `COMPONENT:N` with N counting the occurrences of that component
  in the file's order (the browser's number is not read). All of them are held by one rigid
  group, as in an Inventor assembly.
- **Whether SolidCraft reads a body as written** cannot be decided by the reader, and a
  body it reads otherwise would be a wrong model. So the caller has SolidCraft measure each
  body's STEP alone and leaves out, by name (`Read::leave_out`), what
  `autodesk_core::measure::unusable` refuses, what has no volume and what SolidCraft does
  not import (`body-not-confirmed`, with its reasons). The command line does that unless
  `--no-run` (the report's `check.outcome` is then `not asked`); `--check-only` stops before
  `NAME.sc`. The measure kept (the report's `alone`) names the body as the design does
  (`selfcheck::named_as_design`), not as SolidCraft named it alone: a STEP file opened alone
  whose product has a translator's name (`Open CASCADE STEP translator 6.8 1.1.1`) gives a
  body named after the file, the design's import feature one named as the product, and the
  check of the opened design finds a body by that name (`EnderWire-Open-Initial.f3z`,
  `V0.2R1_Master_Assembly.f3d`: one such component each). The answers are kept with `--cache` (`eval timed`: the reply and its seconds).
  The plugin will do the same through `evaluate`.
- **A design whose components and bodies are not read** (no design segment, a blob object
  not read, not one root occurrence) is one component with every solid `design_blobs`
  chooses for the whole design, each where its blob has it, and no occurrence
  (`structure-unread`, `bodies-not-chosen` or `root-occurrence`; `occurrence-not-placed`).
  It is never DESIGN EXACT: a body of a placed component may stand elsewhere in Fusion. A
  member design in that state is not placed (`other-design-unread`).

Left out, each a loss item with its count (`import::Loss`; `dropped` makes the design
incomplete, `info` and `degraded` do not):

| Code | What |
|---|---|
| the structure's codes | "A design's structure"; an `occurrence-unlisted` occurrence is **not placed** and a loss: nothing proves that it was removed, and a body too many is a wrong model. `occurrence-removed`, `blob-unnamed`, `component-unnamed`: info |
| `occurrence-no-component`, `occurrence-parent-unknown` | the component an occurrence places or stands in is not found |
| `other-design-unread` | an occurrence of a member design whose components and bodies are not read |
| `component-not-placed`, `body-not-placed`, `occurrence-not-reached` | components that hold bodies and that no placed occurrence reaches, their bodies and the occurrences inside them, unless the timeline removed them (`component-removed`, `body-removed`, `occurrence-removed-with-component`: info); `component-without-body-not-placed`: info |
| `root-occurrence-moved` | degraded: a root occurrence with a transform of its own, not applied |
| `body-not-read`, `blob-unread`, `body-not-in-blob`, `blob-missing` | solid bodies the reader does not carry over (its reasons: the report's `totals.bodies_refused`), listed bodies a blob does not hold, a blob that is missing |
| `body-mesh` | degraded: the mesh bodies a component lists (FORMAT.md "Mesh bodies"); the design is its solids |
| `body-no-solid` | info: surfaces, wires, empty bodies ("Checking a design"), less the surface bodies a checked history holds (`totals.surfaces_placed`) |
| `faces-inside-solid` | info: faces inside the material of a solid or without area, which bound nothing (`docs/inventor/MAPPING.md`, "Faces inside the material"); the solid is exact |
| `body-not-confirmed` | SolidCraft does not read the body's STEP as written (`totals.bodies_not_confirmed`) |
| `body-joined-kept` | degraded: a body in the design that the timeline joined into another one, each named with its component as SolidCraft names it (the report's `bodies_joined`): it may be surplus ("Bodies of a join or cut") |
| `design-over-open-limit` | degraded: the design is written whole and is larger than SolidCraft opens by default (256 MiB, `design::OPEN_LIMIT_BYTES`); the item says where the user raises the limit. Named by the command line, which knows the size written |
| the writer's | `occurrence-not-rigid` (a mirrored or scaled occurrence: SolidCraft refuses the transform), `occurrence-inside-itself`, `occurrence-over-placements`, `occurrence-no-component`, with the components and bodies only they place |

**The report**: `root` (the root design's name in the file), `totals` (`designs` placed,
`components`, `occurrences` in the placed designs and `placed`, `bodies` written and
`bodies_placed`, their `solids` and `solids_placed` (a body of several separate pieces is one
body in Fusion and a body for each piece in SolidCraft: `solids_placed` is the number of
bodies the opened design shows; `Schematic practice v1.f3d`: a copper layer of 8 pieces),
`not_solids`, `surfaces_placed` (the surface bodies the histories hold, for each place;
never among `solids_placed`; absent when there is none), `left_out` by code for the dropped items, `removed` by code
for what the timeline removed, `bodies_refused` and
`bodies_not_confirmed` by reason, `step_bytes`), `parts` (each body written: component,
blob, key, record, feature, `step`, solids, faces, tolerance, `alone`: SolidCraft's measure
of it alone, `joined`), `bodies_left_out`, `bodies_joined`, `instances` (each body placement as Inventor's report has
it: the path of occurrence names, the body, rotation by rows and translation in mm composed
down the tree), `loss`, `document` (file, bytes), `check`, `rebuild`.

Nothing is left out for size on the command line (a design over SolidCraft's 256 MiB open
limit is written as it is and named, `design-over-open-limit`; the command line's own
opening then ends with SolidCraft's refusal). The bodies' measures alone run one after the
other.

## The plugin's loop

`fusion_core::selfcheck::import`, the same code in the plugin
(`crates/autodesk-plugin/src/fusion.rs`: SolidCraft is the host's `evaluate`) and in
`autodesk2sc FILE.f3d|.f3z --as-plugin` (`solidcraft-cli` in its place;
`NAME.plugin.json` is the loss report the user would see). The design is the one
"Writing a design" describes, with the same losses; what differs is how SolidCraft is asked.
The plugin sets itself no limit of fuel, time or memory (owner, 2026-12-04): SolidCraft sets
an importer none but 4096 MiB of memory, and no body is left out for its size or its work.
The manifest's `runtime.limits` stay as they are: SolidCraft does not enforce them for an
importer, and other values add an approval step or fail `plugin check`.

1. **The file.** One read; nothing beside it (a `.f3z` holds its member designs, so no
   `input_folder` call is made). Only a file of 4096 MiB or more is refused for its
   size, with a message that says a plugin's memory ends there (`beyond_memory` in the
   plugin: it holds the file whole, and a 32-bit address reaches no further); below that,
   a design whose unpacked streams and STEP texts do not fit ends the import with
   SolidCraft's message, not ours (a design's two streams are unpacked whole to read the
   structure: `Panther.f3d`, 95 MB, has a `BulkStream.dat` of 0.5 MB that unpacks to
   75 MB). A design that refers to
   designs outside the file loses them by name, as on the command line.
2. **Reading** (`import::read_file`).
   The file's bytes are given up to the reader: a `.f3z` is freed once its member designs
   are unpacked, a design once its bodies are read. The solid blobs are unpacked one at a
   time and one body's model is held at a time; only the STEP texts stay.
3. **The check** (`selfcheck::check`). SolidCraft is asked once for many bodies: they are
   staged together as a flat design of import features, each body's STEP under a product
   name of its own (`body-K`, set in the text's header; SolidCraft names an imported body
   after the product and nothing else ties a body to its feature), and the design's features
   (`document.inspect`: the import's warning) and bodies (`inspect.measure`) are read. Each
   body is judged as on the command line (`selfcheck::confirmed`: `selfcheck::unusable` and a
   volume); one that fails is left out as `body-not-confirmed`. The faces SolidCraft's heal
   of the solid says it removed (`N sliver faces between coincident edges removed` in a
   note `healed SMLib's check failures`) count as read: SolidCraft heals an imported solid
   beside what is asked next, so `evaluate` mostly measures the body as written and the
   command line the healed one, a face or more fewer, the same solid (`DecorativePieces.f3d`:
   257 faces written, 257 or 256 read, volume equal to 1e-12; `spring` of `single chanel
   assmebled (spring).f3z`: 15, 15 or 14). Without this the plugin placed a body the
   command line left out. A body short of more faces than the heal names, or of faces left
   out by the reading itself (`faces narrower than 0.015 mm left out`), is not confirmed.
   A staged design holds at
   most 32 MiB of STEP and 500 bodies (`Batch::DESIGN`: SolidCraft's answer for them is held
   whole); a larger design is checked in several, every body in one of them.
4. **When SolidCraft does not answer.** A staged design that fails is staged again in
   halves; before the first answer the smallest body goes alone first. A body whose design
   fails alone while others answer is left out as `body-not-confirmed`. When no design was
   answered at all (two bodies alone, or `evaluate` not there), nothing is left out for it:
   the design is handed over with every body read, and the report's first item says that
   they are unchecked (`solids-unchecked`).
5. **The history** ("History"): each component whose history was read is staged alone,
   its features in place of the import features, and compared with its bodies of step 3;
   then the design as it is handed over, the histories that passed with the solids of the
   other components, is staged once (where those solids are many, the histories without
   them first, and only so when the solids cannot tell anything: "When the history is the
   component"). A solid of another component that is not there as step 3 measured it is
   measured once more before a history gives way for it.
6. **The design** is written as on the command line and handed to the host in pieces.

**The loss report** (`selfcheck::told`), in Inventor's style: the summary (bodies, places,
and in brackets the solids when bodies of several pieces make them more: the number of
bodies SolidCraft shows; components, occurrences placed; whether SolidCraft confirmed them; how much is left out);
then the items: `solids-unchecked` first when it holds; `exact-solids` (what was imported,
and why the timeline's features are not: the reason of "History"), or in its place
`history-checked` with one item for each loss of the history, `history-within-tolerance`
(info, beside it or in its place) for the components whose history equals an approximated
stored solid only within its tolerance, and `base-features` (info,
no loss) for the components of base features only, with `derived-bodies` (info) for
those of them whose bodies are derived, by what from, `forms-only` (degraded: the shape
cannot be edited) for the components of Forms only, and `no-history` (info, once) for
the components of designs that store no history, `pcb-layers-only` (degraded) for the
components that are a copper or soldermask layer of a PCB layout; one item for each loss code
with its count and reasons; and one item, no loss, for what the timeline removed (`removed-by-timeline`).
`details` holds the totals, every loss, `history` (the outcome and its reason, as in the
command line's report), `check` (designs staged, bytes, the outcome),
`memory_mib` (the plugin's memory at its end, read) and the first 200 bodies
left out by name.

**What a large design costs.** Nothing ends the import but the user's Cancel, and a design
staged for the check cannot be interrupted. `PrintNC-V3.0.f3d` (30 MB, 632 bodies) took
171 s and SolidCraft 12.5 GB; `2602e-worlds-robot.f3z` (135 MB) was not finished after 20
minutes. `PrintNC V4 Woodcutter V4.0.38.f3d` (51 MB, 979 bodies, 114 histories) takes 1660 CPU
seconds, 800 s beside other work: a fifth is the bodies' check, a sixth each history alone, half
the openings of the whole design (three, 200 to 420 CPU seconds each), the rest SolidCraft's
opening of what the plugin returns, which is also where its memory peaks (7.3 GB).

**Options.** The manifest has an importer entry for each system; Fusion's (`open-fusion`)
asks for `content` (Inventor's field without `exact`: `checked`, the default, gives the
history only when it gives the stored solids; `history` gives a history that was read all
the same, said in the report's first item `history-kept`, or `history-unchecked` when
SolidCraft was not asked) and `status_colors` ("Colours by import result"). `file_properties`
does not apply (a design's properties are not decoded). `autodesk2sc --keep-history` is
`content` = `history`.

**Colours by import result** (`status_colors`, off by default; `fusion_core::status_colors`):
each component in the design that holds or lost a solid body gets an appearance, in the one
scheme of both systems: its five colours, their names and the order in which the worse one
wins are docs/inventor/MAPPING.md "Colours by import result". Which status a component has,
from the report's `history.components` and the bodies of `Imported::components`:

| status | a component |
|---|---|
| `History` (green) | holds its history, checked (`outcome` `history`, no `reason`) |
| `NoHistory` (blue) | of a design without a timeline or of direct modelling (`no-history`), or of base features or Forms only (`base`): its exact solids, confirmed |
| `NotTaken` (orange) | its exact solids, confirmed, while its design's timeline was refused, not read or did not give them (`outcome` `solids`) |
| `Unchecked` (yellow) | SolidCraft did not confirm the bodies written (`solids-unchecked`), or its history is kept by `content` = `history` unchecked |
| `Lost` (red) | one or more of its solid bodies left out by the reader or the check (`Read::short` and the bodies left out), or its history kept by `content` = `history` although it differs |

Surfaces and wires (`body-no-solid`) and what the timeline removed do not count. The
report's item `status-colors` (info, after `exact-solids` or `history-checked`) gives the
legend with how many components have each colour. The command line (`--as-plugin` too)
writes no colours.

## Checking a design

`autodesk2sc FILE --check -o DIR` (`fusion_core::check`; `tools/check_fusion.py` runs it on the
corpus, design by design, a `.f3z` unpacked once with `autodesk2sc FILE.f3z --designs`). For each
blob that holds bodies of the design ("A design's structure") the closed bodies among those the
design lists are written as STEP and SolidCraft measures
the STEP; its reading is the reference only when it is what was written, by the rule Inventor's
stored solid is held to (`autodesk_core::measure::unusable`: closed, the same number of bodies,
no face left out, none turned over, not "imported as surfaces"; through `fusion_core::selfcheck::unusable`, which counts
the sliver faces a heal removed as read: "The plugin's loop", step 3). The design's verdict is its worst blob's:

- **SOLIDS**: every solid body is carried over and read as written.
- **INCOMPLETE**: what is carried over is read as written; the reader left solid bodies out
  (its reasons are the design's). A body whose every reason says it is no solid body (`solid
  body is not closed`, `wire`, `shell without face`, `body without lump`: a surface, a sketch's
  wire, an empty body) is left out and counted, and does not make the design incomplete. That
  such a body is never a solid the reader failed to close is assumed, not shown. A listed body
  the blob does not hold makes it incomplete.
- **NO REFERENCE**: SolidCraft does not read a blob's solids as written, or a blob cannot be
  read at all.
- **NO SOLID**: no blob, or no solid body in any.

The losses of the choice are in the design's row of `fusion.report.json` (`losses`) and counted
in the run's report ("What the choice of the bodies lost"); they do not change the verdict.

SOLIDS says the exact solids are there to import. It does not say they are the bodies the user
sees (hidden bodies, components the timeline removed: [FORMAT.md](FORMAT.md) "Open questions"),
and no volume from Fusion itself stands behind them: the reader is the one validated on
Inventor's parts, and SolidCraft's reading is the second look.

A blob of which no body is carried over counts as holding no solid body here, whatever the
reader's reasons were (`solid_of` then says `no solid body`): a design whose only refused
bodies are alone in their blobs is SOLIDS (`quadruped-v1-urdf-source.f3d`: four bodies with
`spline-surface (VBL_SURF)`). The second stage reads body by body and names them.

### Checking the opened design

The second stage of `tools/check_fusion.py` (`--no-design` leaves it out), for each file: a
`.f3d`, or a `.f3z` as a whole. Its verdicts are counted by files, apart from the first
stage's, and stand in the row of the file's root design as `opened`. It is Inventor's check
of an assembly ([its mapping](../inventor/MAPPING.md) "Checking an assembly", steps 3 to 5,
with the code of `tools/check_assembly.py`: `expect`, `choose`, `judge`, `Checker`):

1. `autodesk2sc FILE -o DIR --check-only` writes the design; each body was measured alone by
   the importer and is in the design only when SolidCraft reads it as written.
2. The expectation of each placed body (the report's `instances`): volume and area of the
   body alone (relative 1e-6), its centre of mass at R·c + t (1e-3 mm), and the box as "bbox
   only" (1e-3 mm; for a body with spline faces 1e-4 of its diagonal, counted in
   `bodies.box_slack`: Inventor's step 3); within the limits of an approximated solid where the body's `tolerance_mm` is
   above 0. The document's transforms, composed down the tree, must give the report's
   placement for every body (placement only).
3. The design is opened once, headless (`solidcraft-cli run --in`): every body is counted
   by name, and as many placed bodies are measured as the time limit pays for, the cheapest
   first. The answers are kept in `out/cache/BUILD/fusion-designs/`. A design named
   `design-over-open-limit` is not opened: SolidCraft refuses the file for its size, which
   shows nothing right or wrong in it (NO REFERENCE, counted by that code; its placements
   are still compared with the report's).

Verdicts: **DESIGN EXACT** (nothing left out, every body where expected), **DESIGN
INCOMPLETE** (what is placed is right; a `dropped` loss, or placed bodies not compared),
**DESIGN DIFFERS** (a body missing, extra, elsewhere, of another volume or area, or the
design did not open), **NO REFERENCE** (nothing placed although something is left out, or no
body compared: also a design over the open limit), **NO SOLID** (nothing placed, nothing left out), **TIMEOUT** (the wall
clock, or a process ended by a signal, at every stage of the check, as for Inventor's
assemblies: [the Inventor mapping](../inventor/MAPPING.md) "Checking an assembly"; the bodies'
measures alone are kept; a stage of a file that is TIMEOUT once is not started by the runs
after it, and a run lists its new timeouts by stage), **ERROR**. `--only-timeouts`, by hand
for a task about speed, starts the TIMEOUTs of the first two stages again, and with
`--plugin` those of the third. The
report's "What blocks the most designs (opened)" counts files by loss code and by the
bodies' reasons.

### Checking the plugin

`tools/check_fusion.py --plugin` (`--plugin-zip FILE`, default `out/autodesk-import.zip`), a
third stage counted apart (`opened.plugin` in the row): the plugin is installed headless in a
plugins folder of the run's own, each file is imported through it (`file.import`), and every
body of the design SolidCraft then holds is measured where it stands. The bodies are
compared with those the command line places (the second stage's expectations), each used
once, by what a body is and where it stands (`check_assembly.judge`: volume, area, centre of
mass, the box as "bbox only"), never by name: the plugin's design names its bodies as the
command line's only while it places the same ones. The bodies of a component that holds its
checked history in the plugin's report (`details.history.components`, tied to the command
line's bodies by the component's id in the document: `component_id` of the report's
`parts`) are built by SolidCraft from the features: they are held to the limits that kept
the history ("History", step 5: `check_assembly.history_limits`, and the widened limits of
an approximated solid, as a part's history in an
Inventor assembly), counted in `bodies.by_history`; every other body is the stored solid
itself (1e-6). The second stage opens the exact solids only, so this stage is the one that
sees a built body in the design.

**A body that is none of the command line's is measured once more, in the design saved and
opened** (`plugin_judged_again`; the import's script ends with `file.save`). SolidCraft heals
an imported solid beside what is asked next: the process that imports a file SolidCraft's
data folder has not converted yet measures the body as written, the command line's measure
of the body alone and every opened design the healed one, and a heal that rebuilds trims
moves the area past 1e-6 (`Motorcycle Suspension Linkage.f3d`, three copies in the corpus:
`Flip Chip (2)`, 12 faces, area 468.17157 mm² as written and 468.17090 healed, 1.4e-6; the
volume 1.9e-9). The saved design is opened in a process of its own and judged whole by the
same comparison; it counts only when it holds the same bodies by name and none of them is
strange. The row says how many bodies took the second look (`bodies.healed`) and the report
lists the files ("Bodies compared as the saved design holds them"). A body that differs in
both states stays PLUGIN DIFFERS. The stage then says of such a body what the saved design
holds, not what the importing process showed before the heal.

PLUGIN EXACT: every body the command line places, nothing else, and the report names nothing
left out. PLUGIN INCOMPLETE: every body in the design is one the command line places; bodies
are left out and named. PLUGIN UNCHECKED: the same, with `solids-unchecked` as the report's
first item. PLUGIN DIFFERS: a body that is none of the command line's, a body missing that
the report does not name, another number of solid or of surface bodies than the report says
(its `solids_placed` and `surfaces_placed`), or `solids-unchecked` not first. REFUSED: the import ended with a message and no design. NO
REFERENCE: nothing placed though something is left out, or the command line gave no body to
compare with. The report puts the verdicts beside the command line's, says what the import
costs (memory, time, designs staged) and lists each file where the
plugin gives less than the command line, with the loss codes that make the difference. A
recorded run keeps the stage's counts (`plugin` of its row in `docs/results-fusion.json`);
`docs/RESULTS.md` and the progress page show them beside the opened designs', never added.

What it proves: the opened design holds each body the importer read, unchanged, where the
occurrences the reader read place it. It does not prove the reader's transforms or its
choice of bodies and occurrences against Fusion: no export from Fusion stands behind them
([FORMAT.md](FORMAT.md) "Open questions").

## History

`fusion_core::history` reads it, `fusion_core::selfcheck::history` decides, the same code on
both routes. The rule above all is Inventor's: a component is its history only when
SolidCraft builds from it exactly the solids the file stores for it (one the file stores
with approximated faces: within its own tolerance, said apart); otherwise it is its
exact solids, and the report says why. Each component with solid bodies is decided alone,
as an Inventor assembly keeps a part's history only when the part alone would keep it.

**When a history is written** (`history::read`, once for each design of the file: the one
of a `.f3d`, each member of a `.f3z`; anything else is a `Refusal` with a code, and the
component stays its solids):

- **Each component has the features that stand in its item list**, in the feature list's
  order (FORMAT.md "Which component a feature belongs to"), and is read and refused
  alone: `history::read` gives a history or a refusal for each component that has a
  feature. A feature other than a timeline group that names no item list refuses the
  design (`feature-component`); a design whose structure is not read takes its one
  component's history or none (`several-components`).
- **A sketch of another component under an extrude, a revolve, a sweep or a Split** (FORMAT.md "Extrude",
  "Which sketch"; `history::lent`): SolidCraft takes a sketch of the feature's own component
  only. When the sketch's feature stands before the feature that takes it (in the feature
  list when both are in it, else in the timeline), it is put in front of that feature in its
  component, once, and the other component keeps its own. The parameters stay the
  document's. The copies are counted as `sketches-of-other-components` (degraded: in Fusion
  the sketch is the other component's and one). A thin extrude names its sketch by the
  single curves it takes, and that sketch comes along too.
  - **Where the copy stands** (`history::carried_sketches`): on the holder's transform times
    the sketch's frame, when the transform is not the
    identity: where the two components stood when the feature was made, not where they stand
    now. With the identity, or none stored, it stands as a sketch of its own component.
  - A revolve's axis, and the plane of a face an extrude starts from or goes to, are moved
    by the transform of their own holder.
  - One sketch taken by two different transforms is refused (`profile-sketch`: `sketch of
    another component, by two transforms`; no sample), and so is a sketch that does not
    stand before the feature (`sketch of another component, not before it in the timeline`).
  - **A Split by curves of such a sketch** (`history::cut_sketch`) takes it by the same rule, where the
    two components stood alike (else `split`: `sketch of a component that stood elsewhere`); a line or
    parallel lines cut as planes and need no sketch. A sketch such a Split takes as it stands and an
    extrude by a transform is refused as by two transforms. Built: the two components named
    `Component` of `Annelise.f3z` (109529, 109640).
- **A component with no feature in the feature list that makes or changes a body has
  the features of its item list that the timeline alone holds**, in the timeline's order
  (FORMAT.md "Features the feature list leaves out"; `history::unlisted`), and is then
  read and refused as any other: the parts of a PCB design, whose sketches and extrudes
  the list leaves out, get their history; an unlisted base feature alone is
  `base-features-only` below; the other kinds are `feature-kind` with their names
  (`BaseFeature`, ...). A layer's PCBExtrude holds no profile (`pcb-layers-only` below);
  a board's is its drill holes ("The drill holes of a board" below). A feature list without an
  entry ends nothing: every component of its design is read so. `no-features` is left
  for a component whose item list holds no feature at all (`of the component`) and for
  a design that names the classes of a history and has no feature list (none in the
  corpus).
- **A component with listed features has the unlisted ones of its item list among them**
  (FORMAT.md "One command, one feature in each component"; `history::put_beside`), and each
  is read, or refuses the component by its name, as a listed one.
  - **Where**: a copy of a listed feature (same class, same GUID) stands where that one stands
    in the feature list; any other behind the last feature of the component that the
    timeline has in front of it; a RemoveBody never in front of what made its body.
  - Passed over: the entries that change no body (`NEUTRAL`, with ReparentDecal), and those
    not in effect (next).
  - A body moved out of the component takes the unlisted features that act on it along
    (`history::whole_list`), but no RemoveBody and no base feature: those are the mover's own.
- **A feature that is not in effect is left out** (`history::feature_list`,
  `structure::out_of_effect`; FORMAT.md "Suppressed and rolled back"), listed or in the
  timeline alone, a sketch as well as a feature of a solid: no stored solid shows it. Loss
  `suppressed` (degraded), counted for its component, one item for the suppressed ones
  (`01 00`) and one for those rolled back (`01 01`, `00 01`). It is no lost feature: a
  component whose history gives its stored solids without it is whole, as an Inventor part
  is. A component left with base features only is its exact solid and its reason names the
  count. SolidCraft could keep it as a suppressed feature; that is not done, as for Inventor.
  What a later feature in effect takes from one that is left out (its sketch, a face it made,
  the feature a pattern repeats) is missing for it, so that one refuses the component by
  its own reason.
- **A design that stores no history has none to import** (`no-history`; FORMAT.md
  "Designs without a history"): the class table of its `MetaStream.dat` names no feature
  list, no timeline and no feature class. Its components are their exact solids, and
  that is all the file has of them: neither a history kept nor one lost, as a component
  of base features only. Their outcome is `no-history`, they are counted apart
  (`components_no_history`), make no design `partly`, and the report says so once for
  the file ("Design without history", `no-history`, info: how many components, of how
  many designs of an archive), never "Exact solids, no feature history" of them. A
  component of such a design without a solid body is no timeline left out.
- **A body moved into a new component takes the features that made and changed it along**
  (FORMAT.md "ComponentFromBodies", "The features of a moved body"; `history::changes`,
  `brought`). SolidCraft's features belong to one component and build its bodies there, and the
  component the body left no longer holds it ("Writing a design"), so the history can only
  stand in the new one. It holds for a component without listed features whose base feature
  a listed ComponentFromBodies names; its features stand in place of that base feature.
  - **Which**: the record's maker and every feature in front of the mover, in the feature
    list, that changes the record, and the same for the bodies that went into it (joined,
    a Combine's tools, up to that feature); through a third component where an earlier mover
    brought the body. The order is the feature list's, the component's own features behind
    them. A feature that only names the body (a sketch, work geometry, a Mirror that makes
    another body of it, an extrude's start or end face, the Combine that uses it up) does not
    come along. A feature of a kind or form that is not read counts as a changer of every body it
    names, by itself, an edge or a face: it comes along and refuses the component by its own
    reason (`feature-kind: OffsetFaces`, `thread-modelled`, ...). A pattern or Mirror of
    features comes along when a feature it repeats changes the body.
  - **A feature on several bodies** counts for this body only: the edges and faces of a
    fillet, chamfer or thread, the faces of an OffsetFaces, MoveFace, DeleteFace, Shell, SplitFace
    or Draft and the bodies of a Move or Shell that name another record are left
    out (`of_bodies`: `F-L3` and `F-L4` of `Sesame-Micro.f3z`, OffsetFaces3, 2 of its 10 faces), a set of a fillet left without edges with them. The edges and faces are looked up in
    the component the feature is of.
  - **Sketches**: the sketch feature of each profile goes in front of the first feature that
    needs it, once, its numbers unchanged (no matrix). A sketch two components use stands in
    both. **Parameters** are the document's, each once.
  - **The component the body left** keeps its own list, with the RemoveBody the
    ComponentFromBodies makes in its place (`parts_of`, `removed_by`): the body is SolidCraft's
    `remove` there. Only where the mover takes one body and its one RemoveBody names the same
    record; else it stays a kind that is not read (`feature-kind`). It loses nothing by the
    copy. Every feature brought counts in `features-of-parent` (degraded).
    Of the 79 files that named the kind, 8 components have no refusal left and the others give
    their next one. SolidCraft builds `Gear Box`, `WRIST STEPPER HOLDER`, `X/Z Axis` and `Nut`
    to exactly the stored solids; `Parametric Cable Chain v10` and `3D Printable Radial Engine
    v6` have a joining extrude written without names that makes one body of several the file
    keeps apart (`Extrude13`, `Extrude5`; "A join or cut names its bodies"), `drill jig` fails
    at an OffsetFaces, `Wheels Drop Switch` (`Top_Assembly_112926.f3z`) is not checked: SolidCraft
    needs more than 5 GB for that file, with or without this rule.
  - **Refused**, `bodies-of-another-component` with `ComponentFromBodies:` and: `several
    bodies`, `body not found`, `imported body not found` (the base feature has no solid of the
    record), `body made by Combine` (and every maker that is no base feature, extrude, revolve,
    sweep, pipe, loft, Thicken, Form, Convert Mesh, Box, Cylinder, Split, Mirror or pattern; not a
    Combine that cut the body off the one body it changed: "The pieces of a cut"),
    `body made in a third component`, `a feature of another component` (its
    coordinates may be that component's; not for a Combine's tool, next point), `one of a revolve's several bodies` (which is
    which is not known; an extrude's: "Several bodies of one extrude"), `a piece of another body` (the feature that made it changed several
    bodies, or joined; a piece cut off one body brings what made that body).
  - **A Combine's tool made in a further component** (one the body never was in): what made it
    does not come along; the tool stands as the copy the Combine's component keeps of it, as in
    a component's own Combine (`combine-tools`). Read so: `Harness` of `Casing.f3z` and
    `all together.f3z` (five tools, four of them imported bodies); SolidCraft refuses its
    `Combine4` ("SmFace::Test #36 Face Near missing Seam"), so it stays the exact solid.
  - **Another body beside it** (`Brought::beside`): the features can leave more bodies than the
    moved one, which the component does not have: the other piece of a Split or a cut, the source of a
    Mirror or a pattern and its other copies. Each is removed (SolidCraft's `remove`) behind the last
    feature brought (sketches lent between them counted: `history::behind`), in front of the component's own. Features that change only such a body do
    not come along. One without a name is refused: `another body beside it: ` and why
    (`one of an extrude's several bodies` where they are not told apart, ...). A body a
    Split made brings the Split and what made the body it cut.
    29 components (23 files) have no refusal left by this. SolidCraft builds `Bottom` of the
    six inch wallets (`Minimalist Wallet`), `Side (1)` of three `Storage Bin` and a nut each of
    `Optical Path` and `FlangeCutter` to exactly the stored solids. Not built: `Bottom` of the
    six metric wallets and the front of two `Precision Machining Caliper - INCH` (a fillet
    SolidCraft finds larger than the faces beside it), `F-L4` of `Sesame-Micro` and two mirror
    holders of `Optical Path` (OffsetFaces, Shell); `Side (1)` of `Storage Bin_Challenge
    Exercise_CAM` differs. `CNC-Router v34` (5) and `DECODE_Differential_Turret` (1) are not
    checked: more than 15 minutes each.
  - **Not guarded by the tags** (22 of 666 bodies have a face of a feature outside the chain):
    the self-check decides, as for every history. A feature too many or too few costs the
    history, never gives a wrong model.
  - **An imported or pasted body** (its maker is a base feature or a PasteBodies) comes with
    that base feature, in front of all others, and of it only the bodies of the chain's records:
    an import feature for each, its solid from the blob of the component it was in
    (`import::base_steps`). When no feature changed the body, the component's own base feature
    holds it already and its list stays as it is. A pasted body is a copy of its source at the
    paste, so what the source does later does not matter; `pasted-bodies` is counted.
    SolidCraft builds the 81 components this reads (11 files) to exactly their stored solids:
    `nut-bolt assembly v4`, both `Precision Machining Caliper`, `05-0404 - Vise with Hard Jaws`
    and others (four have a base body it heals on import: "History", condition 3).
  - **What is left** (of run 12): 129 components of 44 files (81 parts) wait for a kind in the
    chain: Scale, with Boxes and Cylinders, 35 (10 files), OffsetFaces 13 (10),
    DeleteFace 7 (3), Shell 6 (4), the others several at once. Extrudes of several bodies 10
    (5).
- **Entries that make no geometry are left out** (FORMAT.md "Entries that make no
  geometry"; the table is `NEUTRAL`): what makes, places or removes an occurrence (component
  made or placed, CreateComponent, PasteInstance, a component or fastener inserted from
  another design, DerivedInstance, RemoveInstance: nothing is lost, the occurrences are
  in the design where the file places them), patterns and mirrors of components
  (`component-copies`: the copies stand in their places and no longer follow), joints and
  what else holds occurrences together (the design's loss `joints`, not said again for the
  component), decals (`decals`), conversions to
  sheet metal (the design's loss `sheet-metal-rules`, not said again), position snapshots (loss `position-snapshots`),
  timeline groups, an Unfold's among them (`timeline-groups`: their members are read in the list's order as if
  not grouped), work planes, axes and points (`work-geometry`; a sketch made on a work
  plane stands on the plane of its own placement), canvases (`canvases`), joint origins
  (`joint-origins`: a place for a joint, no body), an electronics package's generator
  (`package-generators`: the features it holds together are read, their sizes no longer come
  from the package's form), what brings a mesh in or changes one
  (`meshes`; the mesh bodies are the design's loss `body-mesh`; a Convert Mesh makes a solid
  and is imported, below) and the Derive features ExternalDerived
  and DerivedContext (`derive-links`: their bodies are those of their derived base
  features, below). They are counted with the component
  they stand in, a group with that of the first feature behind it, and the report's
  `left_out` names them by kind. An entry belongs to the component whose item list it ends
  with, not to those whose occurrences it selects: a joint of the root between two parts
  stands in the root's history only. Not passed over, because they change or move bodies:
  Align, ComponentFromBodies and PasteBodies, which are read; and PCB, which is not
  decided. Arrange is passed over (`arrangements`): the occurrences it laid out are placed where the file has them. That the entries passed over change no solid is the self-check's to
  confirm, component by component: a history that needed one does not give the stored
  solids.
- The user parameters a component's history is given are those its features' parameters
  name, directly or through others; the ones no history names go to the first component
  with a history among those that hold bodies (a history whose body moved out is not in the
  design, `takes_the_rest`). Those only histories that give way were given are the loss
  `parameters-with-history`, by name. `parameters-of-sketches` counts the component's own.

- **A timeline of base features only is no history to import** (`base-features-only`;
  FORMAT.md "Base features"). Fusion keeps the bodies of a base feature without history
  (direct modelling, an imported model), and the stored solids of such a component are
  exactly those bodies: the component is its exact solids, as before, and that is all the
  file has of it. It is neither a history kept nor a history lost: its outcome is `base`,
  it is counted apart (`components_base`), it does not make a design `partly`, and the
  report says "Bodies without history" (`base-features`, info) instead of "Exact solids,
  no feature history" (dropped). The import features are not renamed after the base
  features. Said of a component only when the body objects its `.smbh` (else its `.smb`)
  lists are exactly those the body records of its own base features name
  (`history::base_bodies`); otherwise `feature-kind` with `BaseFeature`.
- **A derived base feature is a base feature** (FORMAT.md "Derived base features"): its
  component stores the copy, so nothing of the source is needed. A component of derived
  base features only is `base-features-only` as above, and its refusal says what the
  bodies are copies of (`what`: `derived: ...`, by the maker its record names: mirrored
  copies of another component's bodies, copies of bodies of another design, copies whose
  source the file does not name); the report names these components in `derived-bodies`
  (info) beside `base-features`. Beside features that are read it is the import feature
  of the next rule, its own bodies those of the list at the head of its record (the
  record names the source bodies too), with the loss `derived-base-features` (it no
  longer follows its source) and the refusal `derived-base-feature` (`record not read`).
  Confirmed by SolidCraft: the root of `Spur Gear - Challenge.f3d` (a derived body, then
  a Move) is its history, the built body equal to the stored one.
  Not imported: the link to the source. Carrying the source's history into the copy
  would need the source component's history read (in another design of the archive: that
  design's), the entries of the record that pair source and copy, and for a mirror the
  plane of the MirrorComponent; SolidCraft's document would have to hold the copy as a
  body that follows another component, which it has no feature for.
- **A base feature beside features that are read is an import feature at its place in
  the history, one for each body it holds** (`Feature::Base`; FORMAT.md "Base features"), the
  former bodies of one edited again left aside (`history::still_made`).
  The solid is the base feature's own body as it made it: the record of the component's
  `.smb` its key names among the last records at the top (`open_base_blob`), written as
  STEP beside the design; the features after it change it as in Fusion. The self-check
  of the component decides as for every history. A base feature that holds no body is
  left out (loss `base-feature-empty`), and so is one whose body is no closed solid
  (`base-feature-no-solid`): the check against the stored solids says whether that
  mattered. Refused, the component its exact solids: `base-feature-body` when a base
  feature's body records name bodies but its own bodies are not found (`own bodies not
  found`), or when a body is in no `.smb` list or its record is not read (`body not
  read`). A face of its body is a profile as every face is.
- **A Form is an import feature of the body it made, at its place in the history**
  (`Feature::Base` with `kept`; FORMAT.md "Form"). SolidCraft has no feature for a
  T-spline, so the Form's shape is not editable there: the loss `forms` (degraded) says
  so for each. The solid is the body as the Form left it: the record of the component's
  `.smb` that its kept list has for the number of the Form's edit's copy
  (`history::form_record`, `form_copies`, `kept_records`), written as STEP beside the
  design; the features after it change it as in Fusion, and a Move, a Mirror or a
  pattern names it as a base feature's body. A Form that holds no body is left out
  (`form-empty`: no body record names it, so it changes no body).
  **A Form's body that is an open surface** is written as an open shell (`Bodies::read_open`,
  `step::write_open`; `History::set_surface`) and is a surface body in the design, as in
  Fusion. SolidCraft gives such a body no volume, so the self-check compares the solids
  alone and of the surface bodies the number (exactly those the history holds and does not
  remove) and the faces (at least as many: SolidCraft may cut a closed face); otherwise
  `history-differs`, `surface bodies`. Nothing would tell that a feature changed such a
  body wrongly, so only a Thicken, a RemoveBody, a Patch of its edges and a Stitch into a solid may name it: any other refuses the
  component (`form`, `body not read`). A body that is no solid and no surface the reader
  carries over (a wire, a mesh) is left out as a base feature's (`form-no-solid`), or
  refuses the component when a later feature names it.
  Refused, the component its exact solids, `form` with: `record not read`; `several
  bodies` (a Form of two or three bodies: which copy keeps which body is not read);
  `body not found` (its body record is not read or not made by it); `body not kept` (no
  record under the copy's number); `body not read` (the record is no body or the reader
  refuses it). A ComponentFromBodies that takes the body is refused as for a base
  feature's. Confirmed by SolidCraft
  (exactly the stored solids): `5-3 Exercise File.f3d` (boxes, the Form, a Move),
  `7-4 Example File.f3d` (the Form a surface; a sketch and an extrude).
- **A Convert Mesh is an import feature of the solid it made, at its place in the history**
  (`Feature::Base`, `History::converted`; FORMAT.md "Mesh bodies"): the body its record names,
  read from the `.smbh` as the step that made it left it (`fusion_core::as_made`), so the
  features behind it change it as in Fusion. The mesh is not carried over: the loss
  `meshes-converted` (degraded). A body that is no solid is left out as a base feature's.
  Refused `convert-mesh: body not found`, when it names no body or several. A timeline of
  converted meshes only, or base features beside them, is `base-features-only`. Confirmed by
  SolidCraft (exactly the stored solids): `Drake 2` of `HapCompass.f3z` and `Gripper` of
  `tangletron-3000.f3z` (two DeleteFaces, three extrudes and a Combine behind it).
- **A timeline in which nothing but Forms makes bodies is no history to import**
  (`forms-only`; `history::nothing_rebuilt`). When every feature of the component is a
  Form, or a base feature or the RemoveBody of a base feature's body beside one, nothing
  would be rebuilt: each body would be brought in whole and equal the stored solid by
  construction. Such a component is its exact solids, as one of base features only: its
  outcome is `base`, it is counted with those (`components_base`; the check and
  `tools/fusion_blockers.py` count it as `base-features-only`), it does not make a
  design `partly` and waits for nothing. Its reason is its own because the words differ:
  Fusion has a history of these bodies, SolidCraft has no feature for it, so the report
  says "Forms as the solids they made" (`forms-only`, degraded: the shape cannot be
  edited) and not "Bodies without history". As for base features it is said only when
  the stored bodies are exactly those the Forms' and base features' body records name;
  otherwise `form` with `bodies not the stored ones`. One feature beside them that
  SolidCraft builds (a sketch, an extrude, a Box, a Move) makes it a history, the Form
  its import feature as above. Samples: `2-16 End Result Sample File.f3d` and `4-6
  Sample File.f3d` (the Form alone), their solids confirmed by SolidCraft.
- **A copper or soldermask layer of a PCB layout is no history to import**
  (`pcb-layers-only`; `history::is_layer`, `nothing_rebuilt`). When every feature of the
  component is the PCBExtrude of a layer (class `2BB91A84`, or `94B9F77E` that names no
  extrude) or a PCBHole beside one, the file holds the layer's solids and no outline of
  it, so nothing would be rebuilt. As for Forms: outcome `base`, counted in
  `components_base` and never as a rebuilt history, and said only when the stored bodies
  are exactly those the PCBExtrudes' body records name (otherwise `feature-kind:
  PCBExtrude`). The report says "PCB layers as stored solids" (`pcb-layers-only`,
  degraded) with the components' names: they cannot be edited. Any other feature beside
  them (an extrude, a base feature, a Form) leaves the component refused. All 24 such
  components of the corpus files up to 12 MB, in six files, are of this kind.
- **The drill holes of a board** (FORMAT.md "PCBExtrude and PCBHole"; `history::drill_tool`,
  `slots`, `through`). The board's PCBExtrude is one sketch, "NAME (drill holes)", and one
  symmetric cut of the tool's length: a circle for each bar of the tool the model blob keeps
  under the feature's number, two half circles and two lines for each slot, never read from
  the finished board. Refused (`pcb-drills`):
  `tool` (anything but round bars and slots of one length along the board's normal; a pad
  with no hole about its centre; holes that touch; a tool that does not end at least 1 mm
  past the board on both sides, as the finished holes' walls would), `board` (the board is no
  extrude from its sketch by a distance), `plating` (below),
  `record not read`. Loss `pcb-drills` (degraded), counted by holes: the layout is not in the
  file, places and sizes are plain numbers. A component built so is a rebuilt history.
  - **The plating** (`CopperHoles`; `history::copper_thickness`) is one sketch, "NAME
    (plating)", on the plane the board is extruded from, and one new-body extrude: in every
    hole of the board's other PCBExtrude a ring between the hole's outline and the one
    smaller by the copper's thickness, which the design's link `369DDC0A` gives. Its distance
    is the board's, the same parameter. Refused (`plating`): no PCBExtrude that drilled in
    front of it, a thickness that is not read, a hole not wider than the copper, a record
    that names points or several bodies. Loss `pcb-plating` (degraded), counted by holes. A
    later feature that names a ring is refused: the rings are not told apart by name.
  - A PCBHole is a hole feature at its own point with its own diameter and depth (both stay
    parameters), when its own tool is exactly that bar; otherwise `pcb-hole`. One whose disc
    lies outside the profile of the board (`regions::clear_of`) removed nothing, and SolidCraft
    refuses such a hole: left out, loss `pcb-holes-empty` (dropped).
- **A sketch drawn inside a base feature**, or one a DerivedBaseFeature brought from another
  design (FORMAT.md, the same words; `history::drawn_inside`, `lent`), is put in front of the first extrude or revolve that takes its profile from it, once
  in each component that uses it, on its frame, named "NAME sketch" after the base feature.
  Counted as `sketches-of-base-features` (degraded: in Fusion it belongs to that feature).
  The base feature has to stand before that feature.
- **An extrude whose profile is of several sketches** is one extrude for each sketch, with the
  same parameters: what they cut or join one after the other is what they cut or join
  together. Counted as `extrude-of-several-sketches` (degraded). Refused (`profile-sketch`):
  `of several sketches, neither a join nor a cut` (a new body would become several), `of
  several sketches, not in one plane` (no sample), and a revolve (`of several sketches`).
- **An extrude whose profile is faces and regions of a sketch** (FORMAT.md "The direction
  and the side", "Faces and sketch curves") is two extrudes with the same parameters: in
  front one of the faces, a sketch `NAME (face)` in the sketch's plane that projects them
  ("An extrude of a face" below) and the extrude `NAME (2)` of it, then the extrude `NAME`
  of the sketch's regions. Both run as a sketch's extrude does, along the sketch's normal:
  the faces' outward normal is not asked. Counted as `extrude-of-faces-and-sketch`
  (degraded). Refused (`profile-faces`): `faces and sketch curves, neither a join nor a
  cut`, `faces and sketch curves: not in one plane` (the faces' normal is not the
  sketch's or its opposite, or their plane is another: no sample), `faces and a sketch
  text`, `faces and single sketch curves`.
  A pattern or a Mirror of that extrude takes all of its extrudes. Such a join names no
  bodies ("Bodies of a join or cut", rule 2).
- **A RemoveBody is SolidCraft's `remove`** (`Feature::Remove`; FORMAT.md "RemoveBody"):
  `{"type": "remove", "bodies": [NAME]}`, the body by the name the feature that made it gives
  it, as for a Move or a pattern (`Known::named`). From then on the body counts as gone: a
  later feature that names it is refused. The history is compared with the stored solids
  without the removed body. Refused (`remove-body`): `body not found`, `body still there` (its
  record does not say it is gone), `one of an extrude's several bodies` (where they are not told apart, "Several bodies of one extrude";
  the one body a join made of all of an extrude's is named, "Bodies of a join or cut", rule 2), `body made by KIND` (a feature
  that is not read), `body of a
  base feature not found`, `bodies of another component`, `body used up`. Samples of the first
  open ones: `Monitor_5-Zoll.f3d` (one of an extrude's), `SMBeeHive1.2.f3z` (`L2`: the body's
  maker is not among the features listed for the component).
  - A piece of a body a cut parted is told by "The pieces of a cut".
  - **A component whose listed features are RemoveBodies only** has the features the timeline
    alone holds too, in the timeline's order (`history::unlisted`): the base feature that made
    its bodies is left out of the list. Base features and RemoveBodies of their bodies alone are
    `base-features-only`: the bodies that are left are as they are stored.
- **A PasteBodies is the base feature it makes** (FORMAT.md "PasteBodies"): `parts_of` leaves
  the paste out of its component's features and the base feature behind it stands in its place
  by the rule above, one import feature for each own body in the component's `.smb`. That is
  the solid as pasted, in the component's own coordinates, so no matrix is applied. Features
  behind it that name the pasted body find its maker. Loss `pasted-bodies` (degraded): the copy
  no longer follows the body it was copied from. A paste whose own bodies, body records and
  holders are not equal in number stays a kind that is not read (`feature-kind`:
  `PasteBodies`). A component of pastes and base features only is `base-features-only`. The
  component a cut body left has its RemoveBody ("A component with listed features has the
  unlisted ones").
  Of 49 components of 14 files that have no other refusal SolidCraft builds 37 to exactly the
  stored solids (26 of them all those of `PrintNC V4 Woodcutter V4.0.38.f3d`). Five differ by a
  Mirror (FORMAT.md "Mirror", open), five fail at a fillet, a chamfer, a cut or a Combine behind
  the paste, two (`M6X30` of `PrintNC-V3.0.f3d`) hold a screw whose edges lie off its faces.
- Every feature of the feature list is a sketch, an extrude, a revolve, a sweep, a Pipe, a Loft, a Box, a Cylinder, a
  fillet, a chamfer, a hole, a Combine, a Move, a Scale, a Split, a Mirror, a rectangular or circular pattern, a
  Shell, a DeleteFace, a Draft, a PasteBodies or a base feature, and one is an extrude, a revolve, a sweep, a Pipe, a Loft, a Box, a Cylinder, a base feature or a Combine into this component (`feature-kind` with the kinds named, `no-extrude`,
  `no-features`, `feature-list`; a Thicken is read and refused by its own rule below). A null entry of the feature list is no feature (FORMAT.md "The
  features in order"); a list whose count its bytes cannot hold, or whose entry is neither a
  reference nor a null, is not read (`feature-list`).
- Every sketch is found by its feature and holds only lines, circles, arcs, splines, conics,
  ellipses and elliptic arcs (`sketch-not-found`, `sketch-curve` with what stops it: `curve`
  for another class or a curve without its sketch, `curve not read` for one whose record does
  not read, `spline SolidCraft's sketch does not take` with the reason: degree above 9,
  weights that differ with a degree other than 2, knots that do not fit or are not clamped). What is left
  out of a sketch is named: a curve without a length (loss `sketch-curves-without-length`);
  the lines that shape a spline, an ellipse or a text (`AE42BAB6`, `58751243`, `F279874A`,
  `16DEFC4D`, `EA3B930A`; loss `sketch-helper-lines`); a text (loss `sketch-texts`); a curve in
  no plane parallel to the sketch's (loss `sketch-curves-off-plane`). A `CC039B2C` object
  is no sketch entity.
- No profile names a curve left out as off the plane, and all curves a profile names lie at
  one height above its sketch's plane (`sketch-3d`; FORMAT.md "Curves off the sketch's
  plane"). In the plane means within 1e-9 cm, one height within the same. A named curve
  that is off the plane is never taken for one the sketch no longer holds.
- Every extrude has the header that is read (`extrude-header`; the named values a
  circuit board's extrude begins with, its colour, its body's name and what it is, are
  stepped over and not imported, as no appearance of a Fusion design is; a value of
  another type refuses), operation new body, join,
  cut or intersect (`extrude-operation`), one side, two sides or symmetric (`extrude-sides` with
  `symmetric` when its measure is neither 1 nor 2; `symmetric to an object`; `two
  sides, to an object and through all`: none seen; `two sides: second side not read`; `two sides, turned`: P =
  1 with one side through all, where FORMAT.md does not know which side it turns), a
  start at its profile's plane, at an offset from it or from a face (`extrude-start`
  with `from an object: ` and why the face below is not had), an extent by a distance, through all or to a face (`extrude-extent`
  with `to an object: ` and why; `no length`; `parameters` when the items the header
  names are not the ones its start and extent ask for; `no length` also for two sides that
  end in one plane), taper angles SolidCraft can build (`extrude-taper` with `two sides that
  end on one side of the start`, `second side through all`, `symmetric, two angles`). For a profile
  of sketch curves the header's direction is not asked: the extrude runs along its sketch's
  normal (FORMAT.md, the same words). These are asked in this order, before the profile.
- Every revolve (FORMAT.md "Revolve") has the header that is read (`revolve-header` with
  its class version) and the operation new body, join, cut or intersect
  (`revolve-operation`). Its settings say how it turns (`turn`):
  - One angle: the five bytes `00 01 01 00 00`, and with a full turn only `01 01 01 00 00`
    and `00 00 01 00 00`.
  - Symmetric, `00 01 01 01 00`: AgainstAngle equals AlongAngle, and the two make no more
    than a full turn, or each is one.
  - Two angles, `00 01 01 00 01`: neither is zero, and the two make no more than a full turn.

  Class version 1 has four bytes, the same without the second. Refused: `revolve-kind` with
  `a surface body` (b2 = 0, unless a later Thicken thickens the
  body: "Surfaces a Thicken thickens" below) or `a setting not known` (every
  other; of class version 1 only one angle and symmetric are known); `revolve-extent` with `to an
  object` (one of the references every revolve seen leaves null is set), `angle not read`,
  `no angle` (0 or more than a full turn), `more than a full turn` (the two sides), `a
  negative angle with a second side` (no sample), `symmetric, two angles`, `a second angle
  its settings do not name`.
- The axis of a revolve is the one line its holder names, and lies in the plane of the
  profile's sketch in every form (`revolve-axis` with `no axis`, `axis not read`, `no
  straight line`, `axis without length`, `not in the sketch's plane`):
  - a line of a sketch, an origin or construction axis or a straight edge: its copy;
  - a sketch line picked without a copy: the one line of that sketch with that number,
    through the sketch's frame (`sketch line not found`);
  - a face: the one line on which all stored cylinders with exactly the tags of the recipe's
    one entry have their axis; where no face has just them, all that have them among others
    (FORMAT.md "A face goes on taking in tags after it was picked"). The copies `C46D3EEB` are not asked, nor their number (`the
    axis of a face:` with `face not read`, `face not stored`, `no cylinder`, `stored in
    several places`).

  Each is moved by the holder's transform. A sketch of lines that lie together in another plane
  than its frame's (FORMAT.md, the same words) is written as one sketch in that plane when a
  full turn of a profile of it makes a solid (`history::sketch_apart`): which way the plane
  faces is not known, and a full turn is the same either way. For any other turn it stays as
  the frame has it, and the profile is refused. The profile is asked as an extrude's; a face as
  the profile is `profile-faces` with `a revolve's`.
- Every sweep (FORMAT.md "Sweep") has the header that is read (`sweep-header` with its
  class version), the operation new body, join or cut (`sweep-operation`) and carries a region of
  one sketch the whole way along curves of one sketch or edges of a body, or a share of the
  way along edges (FORMAT.md "Sweep", "Checked by the solids"). Asked in this order:
  - No guide, or one that leaves a rigid screw motion (`history::screw_of_both`,
    `history::screw_on_surface`): path and guide are edges of bodies (`sweep-guide` with `guide rail` or
    `guide surface` else), and to 1e-5 mm either path and rail are helices of one axis, pitch and
    hand, or the path is a border of a guide surface that this screw carries along itself (both
    borders and the middle line follow it). `sweep-guide` with `guide surface not read`, `guide
    surface beside a path that is no screw`, `guide surface that is not carried along itself by the
    path's screw` and the like for the rest. The guide's distances are 1 and 1, AlongDistance 1,
    AgainstDistance 1 for a profile inside its path, 0 at its end (`sweep-extent` with `a part of
    a path with a guide`). Without a guide the kind is 2, the profile square to the path, or 1,
    parallel to itself (`sweep-kind` with the number for another).
  - A solid with the flags every proved sweep has: b = `01 01 01` (`sweep-surface` for
    `00 01 01`, `sweep-flags` with the bytes for another) and a = `01 00 00` or `00 00 00`
    (`sweep-flags` else; `01 01 00` with a guide surface only). Where b0 is 1 and b1 and b2 are above 1 the bytes were never set and
    neither is asked. K is not asked.
  - No taper and no twist: each item null or 0 (`sweep-taper`, `sweep-twist`; with `not
    read` when the item is no such parameter).
  - The profile, as an extrude's regions, of one sketch that is written
    (`profile-sketch` with `sketch not named`, `single sketch curves`, `no profile`, `of
    several sketches` or what the sketch lacks), or one face of a body, taken as an extrude
    takes it ("An extrude of a face"; `profile-faces` with that rule's reasons, or `a
    sweep's: several faces, or beside sketch regions`). Neither
    the profile's holder nor the path's has a transform that moves it (`profile-sketch`
    with `a sweep's, of a component that stood elsewhere`): `carried_sketches` does not
    place a sketch for a sweep.
  - A path of edges of a body (every selection of the holder is one,
    `history::path_edges`): each selection keeps one copy (`sweep-path` with `edge of a body not stored`, `edge of a body in
    several pieces`); the copy's number leads, in the list of the component's own model
    blob, to an edge that stands alone and reads (`edge of a body not read`,
    `brep::lone_edges`). One edge with two equal shares below 1 is run in part (`edge_run`): it is
    an arc of a circle (`an edge of a body that is no arc of a circle`). It is open (`sweep-extent` with `along a closed edge of a body`), the plane
    of the profile's sketch crosses it once (`along an edge of a body the profile is not
    on`), in its middle (`along an edge of a body from a profile not in its middle`), and
    AgainstDistance and AlongDistance are the same share, above 0 and at most 1 (`along an
    edge of a body, two shares`). Every other path of edges is taken whole (`edges_drawn`,
    then `whole_path` below, or, with one distance 0, the share the other gives:
    `history::run_from`): lines and arcs of circles (`edges of a body that are neither
    lines nor arcs`) of one plane (`edges of a body not in one plane`), each starting where
    the one before it stopped (`edges of a body that do not chain`). A share is run from the end
    of an open path that lies in the profile's plane, or from the nearer end when the plane stands
    in front of a line there: cut where the share ends, or the last line run on straight for a
    share above 1. `sweep-extent` with `a part of the path` where the plane stands otherwise or an
    arc would have to run on.
  - Else the path: every selection of its holder picks a curve of a sketch, by its number or, in
    an older file, by the curve's own object (`history::named_curve`) (`sweep-path`
    with `no path`, `path not read`, `edges of a body` when edges stand among them, `no
    sketch curve`), all of one sketch
    that is written (`of several sketches`, or what the sketch lacks), at one height of it
    (`at several heights of its sketch`, `curve not in its sketch's plane`), each the one
    curve with that number (`curve named twice`, `sketch not as written`).
  - It runs the whole of a sketch's path (`history::whole_path`): of AgainstDistance and
    AlongDistance one is 1 and the other 0, on an open path that has an end in the plane
    of the profile's sketch, or both are 1 on an open path whose ends that plane lies
    between; a closed path with any of the three. `sweep-extent` with `distances not read`,
    `both ways` (both 1 otherwise), `a part of the path` (every other pair of values) or `one way
    from a profile that is at no end of the path`: none of them proved.

  A sketch of another component, its profile's or its
  path's, is lent to it as to an extrude, where neither component was moved.
- Every ContourFlange (FORMAT.md "ContourFlange") has the record and the rule that are read
  (`flange-record` with its class version, `flange-rule`), its sizes as parameters
  (`flange-size`), a position and a height datum that are known and an angle that is not 0
  (`flange-place`), whole edges (`flange-edge` with `a width of its own` or the reason a fillet's
  edge has), one open profile or closed ones of one sketch (`flange-profile`, `profile-sketch`).
- Every Unfold and Refold (FORMAT.md "Unfold and Refold") has the record that is read, a rule with
  a K factor, one body that is found and, an Unfold, one face that stays and is found
  (`unfold` with `record not read`, `K factor not read`, `body not found`, `face not read` or
  the reason a profile's face has).
- Every Pipe (FORMAT.md "Pipe") has the record that is read (`pipe-header` with its class
  version), the operation new body, join or cut (`pipe-operation`), a round section
  (`pipe-section` with `square` or the kind), its size and, of a tube, its wall as parameters
  that make one (`pipe-size`), and a path as a sweep's (`pipe-path` with the sweep's reasons)
  that it runs whole from one end (`pipe-extent` with the sweep's reasons). A path with a
  curve in no plane parallel to its sketch's is taken when it is one spline without weights whose
  knots are even (`history::space_path`; `pipe-path` with `several curves in space`, `a curve in
  space that is no spline`, `a spline in space with weights or uneven knots`, `curve in space not
  read`); there AlongDistance may be above 1 with AgainstDistance 0. A sweep has no such path
  (`sweep-path` with `curve not in its sketch's plane`).
- Every Loft that is not a surface a Thicken thickens (below) has the record that is read (`loft-header` with its class
  version), the operation new body, join or cut (`loft-operation`, with `intersect` for
  that one: no stored solid has shown one through sketches) and makes a solid
  (`loft-surface`). It is two sections of sketch regions or of faces, with or without mapped points, and nothing
  else. SolidCraft's loft has rails, a tip and end conditions too (WORKING-NOTES.md "solid.loft"),
  but where the file could be compared its body is another (the numbers: REFUSALS.md "Forms of a
  Loft"), and only between two sections are its faces Fusion's (FORMAT.md "Loft", "Checked by the solids"):
  - Each section is planar faces of a body, found as an extrude's profile of faces is
    (`loft-section` with `a face` and what is missing), or regions of a sketch
    (`loft-section` with `a point`, `single sketch curves`, `kind N`, or `not read` for a section whose object is not read; `N
    sections` for fewer than two), each of a sketch of its own at one height (`two of one sketch`) that
    is written, picked as a sweep's profile is (`profile-sketch` with the sweep's reasons,
    and `a loft's, of a component that stood elsewhere`; `profile-regions` and the other
    reasons of a profile).
  - Of a region with a hole the outline is taken, with a point in each region within it: Fusion
    runs the loft through the outline and fills the hole, SolidCraft would loft the hole too.
  - No rails (`loft-rails`).
  - Nothing asked of its first or its last section (`loft-condition` with `direction`: an
    angle and a weight, `tangent`: a weight at a section that is a face, or `not read`).
  - Points mapped by hand become `connectors`, the k-th of each section one connector: the curve
    the file names, by its id, and the file's parameter as `at`. Taken on lines only, whose
    parameter is the share of the length (`loft-points` with `not on a line`: an arc's was not
    seen). Each section is of sketch regions (`on a face`) and has as many as the loft counts,
    and the places the lines give are the stored points moved as one (`elsewhere`). Two lofts of
    the corpus have such points: `CUBIC TORCH v11.f3d` 2679, exact, and one of
    `CNC-Router v34.f3z`, not tried.
  - The flags and numbers every such loft has: the four bytes in front of the operation
    1, the byte in front of the count of mapped points 1, the first number of each end 0
    (`loft-flags` with them; what the fourth byte and that number say is open).
  - No more than two sections (`loft-through` with `N sections`, the last asked of the
    record). Rails drawn by the importer would bring `2-14 Sample File v1.f3d`
    within the tolerance (16 of them, 0.013 %), but the designer made none, and the parameter of
    the middle section is known only from the stored solid itself (FORMAT.md "Through three
    sections").

  Between two sections of several pieces that meet tangent Fusion stores one spline face,
  an approximation SolidCraft's ruled faces differ from by 2 in 100 000 of the volume
  (`BiomecanichalLegProsthesisPrototype_Version2.f3d` 407); the check decides, by the
  stored solid's tolerance.

  **A loft between a circle and an outline of several pieces** (`history::pairing`,
  `History::lofts_paired`): Fusion pairs the two by the way around them (FORMAT.md "A circle and
  an outline of several pieces"), SolidCraft otherwise. The loft is written plain; where the history then
  gives other solids it is asked again with `connectors`: up to 6 to each piece of the outline,
  64 in all (SolidCraft's most), each a curve and its `at` in both sections. A section that is a
  face is drawn for it, from the face's copy, for a connector names a curve. Loss `loft-pairing`.
  Only for two sections of one outline each, one of them a circle, the other whole lines and arcs that meet
  tangent, with no points mapped by hand. `z_chain_guide.f3d` Loft1 is whole by it.

  Leads: a point as a section is SolidCraft's apex (`{sketch, profiles: {type: all}, point}` in
  a document). Tried on the two bevel gears of `MOD_JOINT.f3z`, whose rails to the point are
  straight and add nothing: a tooth gap is 8 % smaller than in the file, and the pattern of 32
  of them (65 faces each, where the file has 4) was not built after five minutes. The one
  other, `TinyEngineerHalloween.f3d`, has no stored body to compare. A join of a loft that took a
  body in whole is not counted under "Bodies of a join or cut", rule 1 (four in the corpus,
  none of this form).
  Its body is not brought by ComponentFromBodies ("A body moved into a new component":
  `body made by Loft`, 7 components in 5 files): its sections' sketches stand in the
  component it was taken from and would have to be brought as an extrude's are. Tried
  without that, `blockers` did not end on `BiomecanichalLegProsthesisPrototype_Version2.f3d`
  and `Robotito v3.f3z`: the refusal for a body left beside comes behind the last feature,
  and with every feature stepped over it is taken for a check of the sketches' curves and
  asked again.
- A Thicken (FORMAT.md "Thicken") whose surface body a Form made, into a new body or
  joined to one, is `surface.thicken` of that whole body (`history::thickened`,
  `Feature::Thicken`) with the file's thickness parameter and its sign (negative is against
  the normal, as in the file). To both sides it is two, the second named "NAME (2)" with the
  other sign and joined to the first's body: `symmetric: true` fails on a spline face
  (WORKING-NOTES.md). The surface body stays, as in Fusion. A spline's offset is an
  approximation in both programs, so such a part is WITHIN TOLERANCE by the stored solid's
  own tolerance, by the rule every history has: `7-5` and `7-6 Example File.f3d` (-0.127 %
  of the volume, `tolerance_mm` 0.01935). No file reaches the check with a join yet.

  Every other surface but those of the next item is refused by the feature that made it
  (`thicken-surface` with `body made by KIND`: SurfaceOffset 11, Extrude 2,
  SurfaceStitch 1), so
  that the list of blockers counts it as following where that feature is not read. In front
  of it, each by its own name: a record that is not read (`thicken-header` with its class
  version), an operation other than new body and join (`thicken-operation` with `cut` or
  `intersect`; no file has one), the byte behind "both sides" not 1 (`thicken-flags` with
  it), a thickness that is no length or zero (`thicken-thickness`), not one new body or
  one body joined (`thicken-bodies`), faces or bodies that are not read, none, or of
  several bodies (`thicken-picked` with `not read`, `nothing`, `several bodies`). A Thicken
  of some faces of a body was not found; one would fail the check.
  `Micro Class Drone.f3d` waits for a ComponentFromBodies that takes a body a Thicken made.
  SolidCraft fails to thicken the surfaces of the Vase and of `FlangeCutter.f3z` `Stub`.
- **Patch and Stitch** (FORMAT.md "Patch", "Stitch"; `history::patch_outline`, `Feature::Patch`,
  `Feature::Stitch`). A Patch that fills one run of edges of one body is SolidCraft's
  `surface.patch` of those edges, each named by a point on it, with the file's continuity (0 `g0`,
  1 `g1`). A Stitch whose record says that the surfaces close is `surface.stitch` of its bodies
  with the file's tolerance parameter; it uses them up, and the solid it makes is compared
  with the stored one, which proves the patches too. A Patch's surface may be taken by a Stitch
  only.
  - A Patch whose surface no later feature takes is left out, whatever its outline: it changed no
    solid, and nothing would show it wrong. Loss `patch-unused` (dropped).
  - Refused, the component its exact solids. Patch: `patch-header`, `patch-operation`,
    `patch-bodies`; `patch-outline` with `curves or points inside` (SolidCraft's patch takes
    points and no curves), `regions of a sketch`, `several outlines`, `sketch curves`, `edges of
    several bodies` or `not read`; `patch-continuity` (another value, or not the same at each edge);
    `patch-used` (a feature other than a Stitch takes the surface). Stitch: `stitch-header`,
    `stitch-bodies`, `stitch-tolerance`, and `stitch-open`: the result does not close, and of a
    surface body the self-check sees the number and the faces only. No file would gain by reading it:
    `DecorativeVase.f3d`, held by it alone, stops at the Thicken behind it (REFUSALS.md).
  - Histories by it, on both routes: `2-17 Surface Modeling Example File.f3d` exactly (its Patch
    unused); `7-7 Example File.f3d` and `7-7 End File.f3d` within the tolerance (`tolerance_mm` 0.01935,
    from their Thicken).
- **Surfaces a Thicken thickens.** A Loft, an extrude or a revolve that makes a surface body is
  SolidCraft's own surface feature (`Feature::Surface`: `surface_loft`, `surface_extrude`, `surface_revolve`)
  when a later Thicken of the component thickens that body (`history::sheet_of`): then the
  stored solids prove it. Any other keeps its refusal (`loft-surface`, `profile-sketch` with
  `single sketch curves`, `revolve-kind` with `a surface body`), as nothing would show it wrong. Such a body is counted and guarded
  as a Form's surface (above); a feature other than those a Form's surface may have that names it
  refuses the component (`surface-reshaped`).
  - A Loft: a new body, two sections of single sketch curves, or more with rails, nothing
    asked of its ends, no points mapped, the flags such a loft has (`loft-operation`,
    `loft-section`, `loft-condition`, `loft-points`, `loft-flags`, `loft-through`, each `of a
    surface: ...`). A rail that lies in no plane parallel to its sketch's is drawn in a sketch
    of its own, `NAME (rail N)`, in the plane its lines and splines lie in (loss
    `loft-rails-drawn`; `loft-rails` with `rail in no plane`, `rail of another curve`, `rail not
    read`).
  - An extrude: a new body from its sketch's plane by a distance, one way or symmetric,
    without a taper, of single curves of one sketch (`extrude-surface` with the reason).
  - A revolve: a new body from single curves of one sketch, its turn and its axis as a
    solid's (`revolve-surface` with `sketch curve not read`, `curve on its axis` or what the
    curves are not).
  - The Thicken's sign counts along the stored normal, SolidCraft's along its own surface's:
    a curve's direction × the sketch's normal, whichever way it is extruded or turned (of a revolve turned about its axis with the
    curve), an arc always
    counter-clockwise, of a run the first curve listed. The stored copy of the picked face
    says whether the two agree at a point; if not, the sign is turned (`thicken-side` with
    `face not kept`). A Thicken that picks the whole body has no copy of a face: the body's
    copy names its record, and its faces with a tag of the feature that made the surface are
    asked. A loft's front is not told, so one side of it is refused (`thicken-side`
    with `of a loft`). To both sides it is one `symmetric` Thicken of `2 * NAME`.
  - `Turbine.f3d` has its history by it, within the tolerance (`tolerance_mm` 0.0093).
    `Design 16 v1.f3d` is read whole and stays its exact solid (`history-rebuild`): SolidCraft
    does not build its fillet of 35 mm on the four corners of a band 70 mm wide, a full round
    at each end (WORKING-NOTES.md); its loft already differs (REFUSALS.md). With the file's own surface as an import it builds that
    one and not the next fillet, of 1 mm, so an import would gain nothing.
  - The component `TheHelmet v25` of `TheHelmet.f3z` has its history by its surface revolve,
    within the tolerance (`tolerance_mm` 0.04995), checked alone: the whole file is over the
    check's memory and time.
  - Not thickened, so refused: the two surface revolves of `entire assembly v5.f3z`.
- Every Box, Cylinder, Sphere and Torus (FORMAT.md "Box and Cylinder", "Sphere", "Torus") has the record that is read
  (`box-record`, `cylinder-record`, `sphere-record`, `torus-record` with its class version; `position not known`), the operation new body, join or
  cut (`primitive-operation`), a right-handed frame of unit axes (`primitive-place` with `no
  transform` where its placement does not tell one that is read, `no right-handed frame`;
  without a placement its own matrix alone places it), all its size and offset parameters, none of the sizes zero, and negative only the one along the plane's normal
  (`primitive-size` with the parameter and `not read`, `is zero` or `is negative`; `a torus without a ring`: its tube as wide as its major diameter). A box
  turned against the component's axes has no offsets (`primitive-place` with `a turned box
  with offsets`: none seen).
- **The face an extrude starts from or goes to** (FORMAT.md "The face a selection
  names") is had only when all of this holds; else the component is refused with what
  fails: the holder is read and names one selection (`object not read`, `not one
  object`), of a face, a plane or a point (`a body`; `selection without a plane`, a `5A1BF548`
  with neither a frame nor a point; `selection of another class`). A face is the one the number of the selection's copy
  leads to, whatever its tags; only when the number leads to none, the faces of the design's
  `.smb` blobs that carry exactly the tags of the recipe's first entry. A recipe of
  something else than a face or a vertex and one that is not read where the number leads to
  nothing is `face not read`. The face exists (`face not stored`), is a plane (`face not
  planar`) and one (`face stored in several places`); it is parallel to the sketch (`face not
  parallel to the sketch`), but for the end of an extrude of one side and its start (below). A plane is the selection's frame. A point, of a sketch or a body's
  vertex, stands for the plane through it parallel to the extrude's sketch.
- **A start or an end its object does not tell** (`shown_plane`): an extrude of one side whose
  object is not read, is a body or has an offset from a face not kept as picked starts or ends
  in the one plane square to it in which the faces it made lie (FORMAT.md "The faces it made
  lie at its start and its end"); the offset is in it already. In several planes, on other
  surfaces or without such a face the refusal stays, but that the end of one side may be one
  slanted plane (`made_plane`, `slanted_end`), when all of the profile's points lie before it:
  `to` with that plane as `to_ref`. An end on a face that is not flat goes by the next rule
  first. A start whose object is gone is the profile's plane; the first of two sides whose object is
  gone ends in the plane of the end faces with the first of the extrude's operations.
- **An end on a curved or slanted face** (`Sides::onto`): an extrude of one side ends on the
  face itself, `to` a point of it, with `extend_to_face` when it has no taper (SolidCraft takes
  not both). SolidCraft ends where the point is, so the point is one the extrude meets: on a
  whole cylinder (two whole circles) half way along it, on the near side when all of it lies
  ahead, else on the far side; on any other face a point inside it, as DeleteFace's. The face
  is the copy the selection's number leads to, else the bodies' faces with exactly the recipe's
  tags, which must lie on one surface (`face stored in several places`). Of a face kept only in a
  body the edges are read when they are asked for (`face_courses`); which side of them the face
  lies on is not told there, so a point counts only when from it to the surface's open end an
  odd number of edges is crossed: on a cylinder, a cone or a spline surface with an open end
  (`course_point`; else `no point found on the face`). Where the extrude runs along the face at
  the point so taken, or its edges do not tell the side of a point, the point is where a line from
  inside the profile first meets the face (`Outline::first_met`: a round cylinder, and a ring that the
  line meets once, `Turned::met_once`; `Tapered Impeller - Challenge.f3d` Extrude1). An offset is
  `to_offset`, the item's value turned from the face's outward normal to the way the extrude
  runs; where the normal is not told it is refused (`with an offset, side of the face not
  told`). A face that still runs along the extrude at that point is
  refused (`face along the extrude`), as is one no point is found on (`no point found on the
  face`; `face with an edge not read`; `face without edges`). An extrude of a face ends on such a
  face by the same rule. A spline face, which SolidCraft does not extend past its edges, is
  written without `extend_to_face`: `to` alone is built where the face lies over the whole
  profile (`Prong` of `Yesoul S3.f3d` Extrude10 gives the body the file keeps of that step; its
  Fillet3 is refused by SolidCraft). So is a part of a cylinder met on its far side from outside it
  (`met_before`): extended it is the whole one, and SolidCraft ends at its near side (the round
  of Case Bottom of `Dial Caliper Case.f3d`, r 4: Extrude1 ends 2 mm early, 66682.246 mm³; without
  it 66718.174, the file's step).
- **An end at a face that runs along the extrude** (`sides_reach`): a plane square to the
  sketch, or a cylinder the extrude's sides only touch (`touched`: they end on it where it runs along
  the extrude). The extrude, of one side, has the length its side faces show: every straight
  edge of a face with a side tag of its own operations that begins in the start plane and runs
  along the extrude ends at one height (FORMAT.md "To a face that runs along the extrude"). The
  offset is in it already. Edges of several lengths, or none: refused as before.
- **Two sides, one to a curved or slanted face**: SolidCraft's second side takes no such face.
  With the second side by a distance (no taper, no start of its own) and the first to a curved
  face, the extrude is written as one side that starts where the second ends (`from`, that distance
  against the sketch's normal) and ends on the face: `Piston` of
  `3d-printable-radial-engine-final-f3d.f3d`, second distance −31.902 mm. With the second side
  to an object, or the first to a slanted face, a join or cut is written as two extrudes from the
  one start, each with its own end and offset; the place of its face says which way each runs. Their bodies
  are told as those of an extrude written as several. **Both ends on one side of the start**, one
  flat and one at the face: one extrude of what lies between them, `from` the flat end's plane `to`
  the face. `Bottom Shell` of `Casing.f3z` and `all together.f3z`: its Extrude13 (object 310824)
  on the file's step 24 adds 721.5588 mm³ in SolidCraft as in the file, Extrude21 (389494)
  2323.4412 less the 26.3029 that lie in the body already, the file's 2297.1385. A new body, a
  taper, a wall, the second side through all, faces beside the sketch, two such faces on one side of
  the start, an offset from the face where the flat end lies past it (`extrude-sides`) and a face as
  the profile (`face not planar`) are refused.
- **A start on a slanted face** (`Sides::slope`, `slanted_start`): an extrude of one side by a
  distance, without a taper or a wall, starts in the plane itself: `from` a point of it and
  `from_ref` a plane given by its origin and axes (no feature). Its end is that plane moved along the
  extrude, in SolidCraft as in Fusion. The offset is in the plane. Within 5° of running along the
  extrude SolidCraft starts level: refused (`face along the extrude`). Any other extrude, and
  a face as the profile, is refused as before.
- **An end at a body** (`farthest_end`): one plane as an end at a face. Where a join of one side has its end
  faces in several, it is the length to the farthest from the start that looks on along the extrude: what it
  has past the nearer ones lies in the body already. An end face at a slant or curved, ends on both
  sides of the start, or a farthest one that looks back: not written. Loss `extrude-to-body` (degraded), which names the extrudes.
  `3D Label.f3d` Extrude8: 5.08 mm.
- **Not written**: a start on a curved face (`from` a point of the face builds it, but a pattern or
  Mirror of it starts level: `Tire.f3d`; `REFUSALS.md` "Looked at and not to be had from the history") and an
  end at a body whose faces there are several surfaces (`Top_Assembly_112926.f3z` Extrude12:
  planes at two heights and a cylinder): SolidCraft ends an extrude on one face. An end on a
  picked face and the faces beside it (`Strap` of `Shifter_Cover_single.f3d` Extrude10) is not
  told from one on the picked face alone: it is written so, SolidCraft refuses it or the
  solids differ, and the component stays exact solids.
- **An offset from that face** (ProfileOffset with a start, Side1Offset and Side2Offset with
  an end) counts along the face's outward normal, which only the copy found by its number
  tells; from a point it counts along the sketch's normal, the second side's end against it.
  Another offset than 0 from a face found by its tags or from a plane is refused
  (`with an offset, face not kept as picked`), and so are an offset that is not read (`offset
  not read`) and one that takes an end past the start (`no length`). Of two sides without a taper that
  both go to an object, one that ends where it starts is left out and the extrude has one side;
  any other side without a length is refused (`no length`).
- Its profile is pieces of curves of one sketch that was read, every loop closes, and the
  loops give regions (`profile-sketch`, `profile-curve`, `profile-pieces`,
  `profile-open`, `profile-regions`), or it is planar faces of a solid in one plane, each of which the
  design keeps a copy of alone (`profile-faces`, below). A loop that names curves its sketch
  no longer holds (FORMAT.md "A profile whose curves the sketch no longer holds") is the
  loop its other records close alone, each cut as it says; else the loop that whole
  curves of the sketch which it does not name close in the place of the gone records,
  when those are all "1 of 1", the others are cut by each other alone as they say, and
  one set of as many curves, each running as a record says, exists. For a loop with a gone
  record and one left that says "k of n", n > 1, the one loop new curves close in which every
  record left has the count and the piece it says comes next (FORMAT.md rule 6). No line,
  circle or arc that is construction geometry is lent to a loop, by any of these rules
  (FORMAT.md "Entities"). A loop that still
  does not close (a gone curve, a cut count that is not the sketch's, ends that do not
  meet) is the one loop the sketch closes now: each record left gives the piece it says
  where its count holds and any one piece of its curve where not, and the fewest whole
  open curves the loop does not name, at most 12, close the rest; several such loops
  are none. A hole with no curve left is left out. A loop that is still open is looked for
  on the sketch cut wherever its curves meet (`fusion_core::closed`; FORMAT.md rule 5),
  an outline clockwise, a hole the other way. A curve is new when its id is above every id
  the profile names, or is that of a gone record. The first of these that finds a loop
  decides: (1) more records gone than left: as many whole new curves as the loop has
  records, which every curve left meets; (2) stretches of every curve left, run as the
  records say, and of the fewest new curves; (3) stretches of the curves left alone, of
  the most of them that close one, at least half; (4) as 2 with any curve of the sketch.
  At most 12 lent curves and one for each gone record; of several loops the one that the
  most records fit (count and piece), if one does, else none. What stays refused keeps its
  reason: `profile-pieces`, `profile-open`, and `profile-curve` with `no curve of a loop
  left` (an outline), `loop not closed by whole curves`, `loop closed in several ways`,
  `loop closed the other way round`, `too many ways`, and `several curves of one id`.
  **The regions its faces show** come before the records and all these rules for an extrude,
  also where every loop is as its records say: the start faces the extrude made (tag `(1, op)`, found as for a sketch text)
  are its regions, when the file keeps them whole and every edge around them runs along the
  sketch's curves, to a millionth of the sketch's size; the sketch's regions inside them are
  the profile (`history::shown_regions`). The edges are laid over the sketch, not drawn
  (`text::traced`): one may be a rational spline of any degree, as an offset curve's is, or
  kept only nearly. Whole they are when they have an edge for each side face the extrude made,
  or for each number of one (an edge cut in two has two of one number); of several start faces in a
  blob, a body kept at several times, first the one with its share of all the side faces, its edges
  in them, when that share is more than there are numbers; where a blob's start
  faces do not agree, those alone count whose straight edges all lie in its flat side faces.
  Last, a blob's only start face, of straight edges that all lie in the extrude's own flat side
  faces, counts though a side face is gone, when it has as many edges as the highest number asks for.
  Without such faces the rules above decide; start faces of which some are
  gone are not used else, as they do not say what is missing (FORMAT.md "Extrude", "A start face kept beside others").
  The stored solids decide as for every history. `profile-sketch` says which case it is (FORMAT.md
  "Extrude", "Which sketch"): `a sketch text: ...`, `single sketch curves`, `no profile`,
  `of several sketches`, `sketch not named`, `sketch not in the file`, `no sketch
  object`, `sketch without a feature` (and no base feature found for it), `sketch whose
  feature is not in the timeline`, `sketch behind it in the timeline`, `sketch of
  another component, not before it in the timeline`, `sketch of another component, by
  two transforms`. A sketch text says which of its own
  cases it is ("An extrude of a sketch text" below). Single sketch curves
  bound no region: they make a thin wall ("A thin extrude" below) or a surface, which
  stays refused. `profile-faces` says which
  face profile is not written (FORMAT.md "A profile of faces"): `faces and a sketch
  text`, `faces and single sketch curves`, `faces and sketch curves, neither a join nor
  a cut`, `faces and sketch curves: not in one plane`, `face not read` (its
  recipe), `face not stored` (no stored face has its tags), `no copy of the face alone`
  (only on larger bodies, which are later states), `several copies of the face`, `face
  not planar`, `not along the face's normal`, and of the copy's outline `face without
  edges`, `face with an edge not read`, `face with an edge off its plane` (by more than
  a micrometre), `face with a spline edge`, `no point found inside the face`. A profile
  of several faces has the same names behind `several faces: ` (`face not
  read`, `face not stored`, `no copy of a face alone`, `several copies of a face`, `face
  not planar`, the four of the outline, `no point found inside a face`), and `fewer
  copies than faces` and `in several planes`. Its start and its extents are refused under
  a sketch profile's codes (`extrude-start`, `extrude-extent`, `extrude-sides`,
  `extrude-taper`), `from an object: face not parallel to the profile` and `to an
  object: face not parallel to the profile` where a sketch's say `to the sketch`.
- Every fillet has the header that is read, and each of its edge sets is of one radius
  above 0 with a tangency weight of 1, a full round between flat faces with parallel edges or of the flat
  end between two cylinders of one axis, or a rule fillet (`fillet-header`; `fillet-kind` with `variable
  radius`, `chord length`, `no radius`, `tangency weight`, `other parameters`, `full round, faces
  not found` or `full round of other faces`), of a
  layout that is read (`fillet-set`) (F is 0 or 1, else the layout is not read), with edges, picked faces or both where the layout has them
  (`fillet-selection` with `no edges` or `another object`), each edge a selection with a copy
  (`fillet-selection` with `edge not stored`) whose copies are straight or circular edges or
  edges on an ellipse or a spline whose numbers fit (`fillet-edge` with what it is instead or
  what does not fit: `face`, `ellipse edge`, `spline edge`, ...), and the
  copies of the picked faces told ("**Fillet**" below; `fillet-selection` with `face not read`,
  `face not stored`, `no copy of the face alone`, `several copies of the face`, `fewer copies
  than picks`, `face with an edge not read`, `face without edges`).
- Every chamfer has the header that is read (`chamfer-header`; with `blended corner` for a header of 3 where
  three picked edges meet in a point, or that is not told: a set with picked faces, an edge not read), and each of its sets has the
  sizes of its kind, each above 0 (`chamfer-kind` with `other parameters` or `no distance`),
  their parameters read under the roles of FORMAT.md "Chamfer" (`chamfer-set`), and where two
  sizes differ the face of the first told ("**Chamfer**" below; `chamfer-kind` with `face of the
  first distance not found` or `faces of equal height`), with B
  and L 0 or 1 where the layout has them (`chamfer-chain` with `chamfer` or `set`), with edges, picked faces or both (`chamfer-selection` with `no
  edges`, or with `another object` for a third selection), each edge and face as for a fillet (`chamfer-edge`,
  `chamfer-selection`).
- Every hole (FORMAT.md "Hole") is of class version 3 to 7 with the layout read
  (`hole-layout` with the class version), not tapped, or tapped with
  a thread of a bore that is read (`hole-tapped` with `thread of a shaft`, `thread of class version N` or `no thread`; a tap kind that was never set counts
  as not tapped when the hole has no thread), with b0 = b1 = 1, or with placement 2 at its stored point
  (`hole-kind`, `a setting not known`), its diameter and tip angle, its depth where it has
  one, and the sizes of its counterbore or countersink read under their roles and above 0
  (`hole-size` with `diameter`, `tip angle`, `counterbore` or `countersink`;
  `hole-extent` with `depth not read`), and stands where the bytes say it for certain
  (`hole-position`): its plane is read (`plane not read`), each point is of the kind 6, 10, 12
  or 17 (`point not read`, `point of another kind`); with placement 1 it is one
  point, and its second point, where it has one, is read (`second reference`); with
  placement 2 it is one point that already has each distance it names from its straight
  edge or its planar face, or else two straight edges in the hole's plane that do not run
  alike and a distance from each, and one of the four places they give is nearest to the
  stored point (`distances from edges`).
- Every thread (FORMAT.md "Thread") is of class version 2 to 5 with the layout read
  (`thread-layout` with the class version), of any profile angle. A modelled one stands on faces that are read, all
  copies of each with one axis and reference direction, on a body that has a name
  ("Bodies of a join or cut"), over the whole length or a length that is read from an offset
  of 0 (`thread-modelled` with what stands in the way).

**What is written**

- **Numbers**: rounded to twelve decimals (`history::num`), not the nine of the Inventor side. With nine,
  the arcs that meet smoothly in the file meet at a small angle, and SolidCraft's blends stop there:
  Fillet1 of `[a]_Thumb_Nut_x3.f3d` (24 arcs in the sketch) is refused with "Fillet Surface Computation
  Failure" at nine and builds exactly the stored solid (643.253738 mm³) at twelve.
- **Parameter** → a SolidCraft parameter: the user parameters, then the distances of each
  extrude and its taper angles other than 0, the radius of each fillet, the distance of each chamfer and the sizes of each
  hole. The expression as typed when it is made only of numbers with a unit SolidCraft
  reads as Fusion does (`mm`, `cm`, `m`, `in`, `ft`, `deg`, or none), names of parameters
  written, `+ - * /` and brackets; otherwise the stored value (cm × 10 = mm, radians as
  degrees) and the loss `parameter-value`. Each parameter is written after those its
  expression names. Not written, each a loss: a `Text` parameter (`parameter-text`), a unit
  that is neither a length nor an angle (`parameter-unit`), a name that is not letters,
  digits and `_`, stands for a unit or function, or is taken (`parameter-name`), a parameter
  object of a layout not read (`parameters-unread`), and the parameters of sketch
  dimensions and the taper angles of 0 (`parameters-of-sketches`: nothing written follows them).
- **Sketch** → a sketch feature on the plane of its frame, never of its feature's placement
  (FORMAT.md "A sketch stands on its frame"; `sketch-frame` when it is not read) (`origin`, `x_dir`,
  `y_dir`, lengths × 10; the identity: the origin's XY), with its lines, circles and arcs
  between points that are all fixed, no constraints or dimensions (loss `sketch-fixed`).
  A line that runs along a whole circle and ends 1e-7 to 1e-5 mm inside it (Fusion's tangents
  miss by a few 1e-6) ends where it meets the circle instead, unless another curve ends there
  too (`on_circle`): SolidCraft loses the circle's region otherwise ("unknown profile at ...").
  What is cut off lies on the circle within that depth, so it is no loss. Samples:
  `spool_holder.f3d` Sketch4 (two lines, 2.8e-6 mm inside), `Arm steering right v15` of
  `Full Kit Rev2 Assembly.f3z` Sketch1 (3.3e-6 mm).
  When another curve does end there, the circle is written with the radius that ends at that
  point, smaller by the same depth (`radius`). Sample: `New assembly.f3z`
  "Extruder mechanism" Sketch4 (5.7e-7 mm; built, 16330.93005 mm³ for the stored 16330.92997).
  A spline the sketch has twice, run the same way or the other, is a construction curve the
  second time (`drawn_before`): SolidCraft loses the regions along two splines that lie on each
  other, with the same message. Sample: `Splad v25.f3z` "Case Top" Sketch6.
  A line within another that is longer by at most 1e-4 mm at each end is a construction
  curve too (`within_line`), for the same reason. Sample: `Splad v25.f3z` "Case Bottom"
  Sketch9 (80 nm at each end).
  So is an arc within another of the same circle whose ends lie at most 1e-3 mm from it
  (`within_arc`): the regions along the two leak. Sample: `pcb_din_clip_x3.f3d` Sketch6 (6e-4 mm;
  Extrude6 4966.16 mm³ with both for the file's 4412.20).
  A spline is written as stored: `spline` with `control`, its degree, knots and control
  points; a conic as the same with its weights (loss `sketch-conics`, degraded). Curves at
  another height than the sketch's plane stand in a sketch of their own, on the plane moved
  by the height along its normal, one for each height (loss `sketch-heights`, degraded): an
  extrude takes the one that holds its profile's curves and so starts there; a revolve takes
  the sketch in the plane, or the lowest when no curve lies in it. A whole ellipse is an `ellipse` (centre, the end of its longer half-axis, the
  shorter radius). An elliptic arc is the same curve as a rational spline of degree 2,
  because SolidCraft's sketch has no ellipse with ends (loss `sketch-ellipse-pieces`,
  degraded: it is no longer an ellipse to the user). A profile names the pieces of a cut
  ellipse along its angle from its start angle (FORMAT.md "A cut ellipse in a profile").
  No profile bounded by a spline or an ellipse of a corpus file is confirmed by a built
  history yet; the check decides each one as for every history.
- **Revolve** → a revolve of its sketch: the profile as an extrude's, the axis as a line
  (`axis` of type `line`: the start of the line the file keeps for the axis, mm, and its
  unit direction, in the component's coordinates, whatever the axis was picked as), the
  angle as the AlongAngle parameter's name (the angle in degrees when the parameter is
  not written) with the sign it has in the file, `convention` `sketch_normal`, the
  operation `new_body`, `join`, `cut` or `intersect`. Symmetric: `symmetric` and `angle`
  `2 * (NAME)`, SolidCraft's angle being the whole turn; a full turn to each side is a plain
  `NAME`. Two angles: `angle2` the AgainstAngle parameter's name, to the other side. A positive
  angle turns the profile to the side the sketch's normal points to in the file as in SolidCraft, whichever way the axis
  points (FORMAT.md "Revolve", "The side of the angle"). The axis no longer follows the
  sketch line, the axis, the edge or the face it was picked as: loss `revolve-axis-fixed`
  (degraded), counted by revolves. Body names as for an extrude.
- **Sweep** → `solid.sweep` as SolidCraft saves it: `sketch` and `profiles` the profile
  as an extrude's (the region's points, or the sketch `NAME (face)`), `path_sketch` the path's sketch and `path` the
  ids its curves have there, in the file's order, `operation` `new_body`, `join` or
  `cut`; the profile square to the path is SolidCraft's default, and `"orientation": "parallel"` stands for
  the kind 1. SolidCraft carries the profile
  along the whole path, which is why a share of a sketch's path is not taken. It starts at the
  path's first curve: where only the last end lies in the profile's plane the ids are written in
  reverse, for a pipe too. Body names and the bodies a join
  acts on as for an extrude. Its distances, taper and twist are not written: loss
  `sweep-fixed` (degraded), counted by sweeps; their parameters are part of that loss, not
  of `parameters-of-sketches`.
- **A sweep with a guide that leaves a screw** → one `coil` of the sweep's own name on its sketch:
  the axis, pitch and turns of the path, `clockwise` for a left-handed one, the profile carried rigidly
  as the file's is. `solid.coil` takes one closed region, so a profile of several SolidCraft
  regions stands as their outline in a sketch `NAME (outline)`; a profile that stands inside its path too, its plane
  carried back along the screw to the path's start. Losses `sweep-as-screw` and
  `sweep-outline-drawn` (degraded). `screw_handle.f3d` opens so with its whole history.
- **Pipe** → `solid.pipe` as SolidCraft saves it: `path_sketch` and `path` as a sweep's,
  `diameter` the parameter SectionSize, `wall` the parameter SectionThickness for a tube and
  nothing for a bar, the operation and the bodies as a sweep's. Loss `pipe-fixed` (degraded),
  counted by pipes: its distances along the path, and the thickness a bar keeps for nothing.
  **A path in space** is a 3D sketch `NAME (path)` in front of the pipe (WORKING-NOTES.md "A 3D
  sketch"): the spline by its control points and degree, in the component's coordinates, and for
  a share above 1 the straight piece past its end as a second curve. Losses `pipe-path-drawn`
  and `pipe-past-end` (degraded), counted by pipes.
  **A tube that is a new body and whose path has an arc tighter than the tube's radius** is the
  bar and, behind it, a pipe `NAME bore` that cuts `size - 2 * wall` out of it: SolidCraft's
  own wall keeps more in such a bend. Loss `pipe-bore` (degraded).
- **Loft** → `solid.loft` as SolidCraft saves it: `sections` in the file's order, each
  `sketch` and `profiles` as an extrude's profile (the points of its regions; a section
  that is faces has a sketch `NAME (face)` in front of the loft with a link for each face,
  and `linked_faces`, as an extrude of faces), the operation and the bodies as a sweep's. Nothing of it is left out, so it has no loss.
- **A sweep along edges of a body**: the importer draws the path in a sketch of its own,
  `NAME (path)`, written in front of the sweep; the edge as it was picked need not be on the
  body any more. A whole path is drawn edge by edge in the plane the edges share. Of one edge
  run in part the sketch holds that part as an arc:
  its plane the circle's (origin the centre, x the curve's major axis, y the normal × x),
  the arc about the origin from the edge's start + (1 − share) · half to its end − (1 −
  share) · half, half being half the edge's angle (FORMAT.md "Sweep", "The distances").
  The sweep takes that sketch as `path_sketch` and its curves as `path`. The path no longer
  follows the body. Of a chain run for a share the sketch holds the lines and arcs that share
  covers (`run_from`), from the path's own end, also where the profile stands in front of it. Loss
  `sweep-along-edge` (degraded), counted by sweeps, beside
  `sweep-fixed`.
- **The frame of a Box or Cylinder** is X·P·M (FORMAT.md "Box and Cylinder"): the plane it was
  drawn on may be another component's, and X carries it as it stood then, never the
  placements the file stores now.
- **Cylinder** → SolidCraft's `cylinder`: `base` the origin of the file's frame, `axis` its z,
  `radius` `(NAME) / 2` with the Diameter parameter's name, `height` the Height parameter's
  name with the sign it has (a negative one runs against the axis in both).
- **Box** → SolidCraft's `box`, which lies along the component's axes only, when the file's
  frame does: `corner` the frame's origin, each length on the component's axis its own runs
  along (`length` x, `width` y, `height` z), `-NAME` where it runs against it (a negative size
  runs the other way). An offset that is not a plain zero stands in the corner with its
  parameter (`12 mm + NAME`); a plain zero is the corner itself and its parameter is not
  written.
- **A Box turned against the component's axes** → a sketch on the frame's plane, `NAME (base)`,
  a rectangle from the fixed origin whose two lengths follow DistanceX and DistanceY, and an
  extrude of it by DistanceZ.
- **ContourFlange** → SolidCraft's sheet metal, by its form:
  - closed profiles → `sheet_base`, a point in each region; `flip` when the record's direction,
    turned round by its flag [7], goes against the sketch's normal; with flag [8] an extrude to
    both sides by the rule's thickness, since `sheet_base` has one side only (loss `sheet-as-extrude`);
  - an open profile → `sheet_contour` with the curves and the distance, `symmetric` with flag [5],
    `flip` with flag [7];
  - edges → `sheet_flange`: a point on each edge, height and angle by their parameters, position
    1 `material_outside`, 2 `inside`, 3 `outside`, `height_from` `inner` or `outer`. A negative
    angle is written as the positive one with `flip`. The flange names its body, and the feature
    that made that body gives it the name.
  - The rules go into the design's table `sheet`, one for each name and set of values; a second one
    of the same name gets a name of its own. `corner_relief_shape` is `tear`, the only one that
    cuts no more than the gap. A rule without a K factor gets SolidCraft's 0.44: loss
    `sheet-k-factor` (degraded); it counts for the flat pattern only.
  - Components with sheet metal are written behind the others: a tapered cut of another component
    behind a sheet is refused ("this sheet machining cannot be read back onto the sheet", named
    bodies or not) when the two overlap, each in its own space.
  - **SolidCraft builds it otherwise** where two flanges of one sheet meet at a corner: Fusion's gap
    goes on as a slot through both bends, SolidCraft's bends meet in a point (46.3 mm³ more in
    `Angle_Adjustable_Support v11`; no `corner_relief_shape` gives it). Such parts keep their exact
    solids. It also refuses a cut across a bend (the enclosure of `FlangeCutter.f3z`).
- **Unfold**, **Refold** → `sheet_unfold` of the body: an Unfold with `fixed`, a point inside the face
  that stays, a Refold with `refold`. What stands between is read as it is anywhere else. The K
  factor counts here, so SolidCraft's 0.44 never stands in for one that is not read.
- **Sphere** → SolidCraft's `sphere`: `center` the origin of the file's frame, `radius`
  `(NAME) / 2` with the Diameter parameter's name.
- **Torus** → SolidCraft's `torus`, `major` the ring's radius by FORMAT.md's table (`(D - d) / 2`
  with the parameters' names), `minor` `(d) / 2`, when it lies flat (its axis along the
  component's z) and its ring is wider than its tube: SolidCraft's has no axis and refuses
  the rest ("torus needs major > minor > 0"). Any other is a sketch `NAME (base)` through its
  axis and a full `revolve`: the tube's circle, or of a tube that reaches over the axis the arc
  on one side and the axis (`torus_outline`). The sketch's distance follows a parameter of the
  importer's own, `torus_ring_N`, because a dimension names one parameter. Measured in
  SolidCraft: `HapCompass.f3z` "Shell-bottom-outside" 187.52248 mm³ (2π²Rr² = 187.5225), the half
  ring `round_hydrogel_mould_smaller v5.f3d` 676 cuts 34.6978 (34.6978). Both components are read
  and stay their exact solids for fillets after it that SolidCraft refuses.
- **Coil** → SolidCraft's `coil`, right-handed, with the file's parameters: `diameter`, `position`
  (-1, 0, 1 of the file's 1, 2, 3), `pitch` and `turns` from the two sizes it is told by
  (`(height) / (turns)`, `(height) / (pitch)`), `section_size`; of a triangle `(size) * 2 / sqrt(3)`,
  SolidCraft's size being the side. A negative height or pitch turns the axis round, the hand
  stays. SolidCraft starts at the direction x made square to the axis, along ±x at axis × y
  (measured in 0.68.0); `start_angle` turns it to the file's x (`coil_start`).
  - SolidCraft's own triangle points at the axis. One that points outwards, inside its diameter, is
    drawn in a sketch `NAME (section)`, apex on the diameter, with the file's parameters as its
    sizes, and the coil carries that sketch.
  - Refused: `coil-record`; `coil-section` with `a triangle that points outwards, not inside its
    diameter`, `not known` (2, a square by the look), `position not known`; `coil-size`
    with `tapered`, `ROLE not read`, `ROLE is zero or negative`.
  - `ThorHammer.f3d` opens with its whole history, the coil a cut of it.
    `leadscrew_t8_200mm v1` of `the-circuit-graver-ii v42.f3z` is read and not kept: the coil is
    cut, but its Chamfer1 at the helix's edge leaves the body as it was in SolidCraft, after 90 s.
- Box, Cylinder, Sphere and Torus alike: a size whose parameter is not written is its length in mm;
  operations and body names as for an extrude; the plane, face or point the shape was placed
  on is no longer followed: loss `primitive-fixed` (degraded), counted by shapes.
- **Extrude** → an extrude of its sketch: the profile as one point inside each region
  (the regions of the profile's loops, FORMAT.md "Profile", found by
  `autodesk_core::regions::picks_with_strips`; a point inside the outer loop and outside every
  hole, each outline of the profile for itself, as one's hole can be another's outline; an outline
  that holds no region of the sketch is refused, `profile-regions`; a strip some micrometres wide between two lines that miss each other is a region too,
  wider than 1e-7 of the profile's size: `soldering jig v4.f3d`, Extrude1;
  Key Spacer of the two `ProMicro-16-Keypad-Breakout` designs, `base_link` of the `quadruped`
  ones, CabinetTopPad of `TinyEngineerLcdCabinet.f3d`), the
  distance as the parameter's name (`-name` for a negative value, a length in mm when the
  parameter is not written), the operation `new_body`, `join` or `cut`, and SolidCraft's
  own extent for each kind (FORMAT.md "Extrude"):
  - one side: `total_distance`, the direction `positive` for a positive distance, else
    `negative`: both programs run along the sketch's normal;
  - symmetric: the direction `symmetric`; measure 1 (the whole length) `total_distance`,
    measure 2 (each side's) `legacy_per_side`;
  - through all: `through_all` with the distance `0`; one side: the way from
    the start faces it made to its end faces, where a blob keeps both; else `positive`, or
    `negative` when the header's byte P is 1;
    symmetric: `symmetric`; a join also with
    `through_all_to_corner`, which changes joins alone (docs/WORKING-NOTES.md): no file shows one, all 180 such
    extrudes in the histories read from the corpus's files up to 12 MB are cuts;
  - Two sides: the first side as one side is, the second as `distance2`, a length against
    the first side's direction as in the file; or `through_all2` with `distance2` `0`
    (without that length SolidCraft leaves the second side out and says nothing). Both are
    the parameters' names without a sign of their own: `direction` is `positive`, and a
    parameter that is negative turns its own side only;
  - Taper angles: `taper`, and for two sides `taper2` (both or none: SolidCraft gives the
    second side the first one's angle when it is missing), the parameters' names. The sign
    is the file's: a positive angle widens the way the side runs in both. An angle of 0 is
    not written. SolidCraft refuses a taper on two sides that end on one side of the start
    ("not supported yet") and with a second side through all;
  - a start offset: `start_offset`, the ProfileOffset parameter's name (a length in mm
    when it is not written). SolidCraft measures it along the sketch's normal whatever the
    direction, and lays a symmetric extrude about the moved plane, as Fusion does. Which bodies a join or cut acts on is taken over
  in one case only ("Bodies of a join or cut" below, rule 2); else every body it meets, and the check decides. An extrude that makes a new body gives its
  bodies names (`body_names`: `Body` and the id of the body record) only when a later
  feature names one of them; else SolidCraft names them.
  - from a face: `from`, a point in the face's plane, moved by the offset from it, 10 m
    along the sketch's x from its origin. SolidCraft starts at the plane through it parallel to the sketch, but where a
    face of any body of the design lies at the point, at that face's plane, whatever its
    direction. So not the sketch's origin, where many parts have a face (`Test Plate` of
    `EnderWire-Open-Initial.f3z`: a pulley's end face took its rims), nor a point of the
    profile (`Bottom_Battery` of `ESP32_TouchDown_Case_with_Grid.f3z`: the mirror of the cut
    left the face); the distance and its direction as from the profile's plane. The start no
    longer follows the face: loss `extrude-from-face` (degraded), counted by extrudes.
  - to a face: a `distance` in mm, from the start (the profile's plane, its start offset or
    the face it starts from) to the face's plane moved by the offset from it;
    the direction `positive` when that way is along the sketch's normal. Of two sides each
    end at a face is such a length with its sign, `distance` along the normal and `distance2`
    against it; an end by a distance keeps its parameter, and so does a start offset. SolidCraft's own
    extent to a face (`to`, a point) is not written: the file's face is a plane, not a
    point on a face that the rebuilt body is known to have. The length no longer follows
    the face or its offset's parameter: loss `extrude-to-face` (degraded). The check against the stored solids
    decides as for every history.
- **A profile that is not read** (its face is not stored, its sketch is not in the file or was
  refused, its loop does not close, ...) is drawn from the start faces the extrude itself
  made (FORMAT.md "Extrude", "An extrude keeps the faces it made"; `history::own_profile`,
  `text::started`, `text::profile`): a sketch `NAME (profile)` of plain curves in front of the
  extrude, which takes all its regions. It lies in the start faces' plane, for a symmetric
  extrude half way to the end faces; its normal is the way the extrude ran, or against it
  where the extrude's side is the negative one. Taken only where every blob that keeps a side
  face for each edge of the start faces (of a blob with the body twice: of one of them) shows the same outline, and not for a thin wall, two sides, a
  start offset or a start at an object. Loss `profile-outlines` (degraded): the outline
  follows no change of the sketch or the face it was. The check against the stored solids
  decides.
- **A sketch with a curve twice**: where two of a sketch's curves run along each other (an arc
  drawn over a circle, a line over a longer one, to 0.001 mm; `history::runs_double`),
  SolidCraft can find other regions than Fusion: it fills a hole, or finds none at some of the
  points. A history with extrudes of such a sketch that gives other solids or is refused is asked
  once more with the outline of the regions they take, from the loops the file keeps
  (`history::regions_outline`; what parts two of the regions is left out), each as a sketch
  `NAME (profile)` of plain curves in the sketch's plane in front of its extrude. When that
  gives the stored solids it is asked again with each outline left out in turn, so that no more are drawn
  than it takes (`History::with_drawn_profiles`, `selfcheck::doubled_drawn`). The file's sketch
  stays as it is. Loss `doubled-outlines` (degraded): the extrude no longer follows its sketch. Not for a thin
  extrude or regions of several sketches. `Drone_5pol` of
  `mira_assembly.f3z` (Extrusão1), `Design 19 v1.f3d` (Extrude1).
- **An extrude of a sketch text** (FORMAT.md "Extrude", "A sketch text") takes the text's
  outline from the faces the extrude itself made (`history::text::outline`), never from a
  font: a sketch `NAME (text)` of plain curves in the text's plane, in front of the extrude,
  which takes its regions and is written as any other. The text stays in its own sketch as a
  loss. Loss `text-outlines` (degraded): the text is plain curves, no text any more, and
  follows no change of the sketch.
  - The outline is the edges of the start faces (tag 1) of the extrude's own body, which a
    model blob keeps from before the join or cut. A face counts only with one tag that holds
    the extrude's own operations alone: copies of a later pattern, Move or Mirror and faces
    that grew together with another feature's are passed over.
  - An extrude of one side runs along the text's own front, which can be its sketch's back: where the way from
    the stored start faces to the end faces (tag 2) is against the sketch's normal
    (`history::text::way`), the written sketch's x axis is turned round, so that its normal is the
    text's. Where no blob keeps both faces the sketch's normal is taken. Not seen: such a text with a
    start offset or two sides.
  - **Texts in several parallel planes** under one symmetric join or cut are an extrude for each
    plane, each on a sketch of its own (`history::text_planes`, `text::outlines`; loss
    `extrude-of-several-sketches`). A start face belongs to the text plane it lies nearest to.
    The texts are whole together, by the next point's count over all of them. Of one side or two,
    or for a new body, they stay refused (`of several sketches, not in one plane`; no sample).
  - It is not written as SolidCraft's own sketch text: that one takes an installed font by name, a font
    file or its built-in font (`sketch_text.rs`), so its outlines are not told to be Fusion's.
  - It must be whole: as many edges as side faces have numbers, or as there are side faces (an
    edge cut in two has two of one number), and either no gap in the numbers
    or a region at least for each character of the texts that is not blank. Every blob
    where it is whole must give the same outline. A later feature that cut part of the
    text away leaves edges without a side face or characters without a region: refused. What
    the count cannot see is a character lost whole while others have two regions (`ii`) in a
    text whose numbers have gaps (no sample); the stored solids decide then as always.
  - Refused (`profile-sketch`, `a sketch text: ...`): `its faces not kept` (no blob has a start
    face of the extrude), `its faces not all kept`, `two outlines`, `a start that is not flat`,
    `a start beside the sketch's plane`, `edges not read` (also a spline kept worse than to 0.001 mm, and an edge that is a part of a
    closed spline; one that is a part of an open one is cut out of it, the same curve:
    `Nurbs::part`), `an outline that does not close` (also loops that touch at a
    point), `its regions not found`, `of several sketches, not in one plane`, `beside single
    sketch curves`, `with a taper angle on two sides`, `its operations not read`, `its sketch
    not named`; and `a sketch text beside sketch curves`: the faces of regions taken beside
    the text have the same tags, so the two are not told apart.
- **A thin extrude** (FORMAT.md "Extrude", "A thin extrude") is SolidCraft's thin extrude:
  no regions (`profiles` `all`), `thin` with the curves by their ids in the written
  sketch (`curves`, `whole_curves`), the thickness parameter's name (`thickness`) and the
  side: W = 1 none (half to each side), W = 0 `inside`, W = 2 `outside`. Start, extent,
  sides, operation and bodies as for any extrude. SolidCraft takes `inside` as the inside
  of a closed chain, as the inner side of a chain that bends, and as the left of a chain
  with nothing between it and its chord, in the direction drawn; that this is Fusion's
  side is measured for W = 0 on closed chains only (what the step removes, on another
  body than the step's own) and proven for W = 2 on one open chain: the stored solids
  decide as for every history. A sketch of a component that stood elsewhere is carried as one
  whose regions are taken ("Where the copy stands"). **Of regions** the wall runs along the
  curves of their loops (`region_curves`); where a loop runs along a part of a curve or two
  loops share one, the outline of the regions together is drawn as a sketch `NAME (profile)`
  in the sketch's plane (`joint_outline`; counted as `thin-outlines-drawn`, degraded). Of two
  sides both walls have to be the same, SolidCraft has one for both. Refused (`extrude-thin`):
  `not of single sketch curves` (faces, a text, or regions beside single curves), `curves of
  several sketches`, `regions of several sketches`, `regions not read`, `sketch curve not read` (a selection that is not read, a curve
  twice, a number that is not one written curve of one plane of the sketch), `wall place
  not read` (another W), `no thickness`, `two thicknesses`, `with a taper angle`. Single
  sketch curves of an extrude that is not thin make a surface ("Surfaces a Thicken
  thickens"); of one nothing thickens `profile-sketch` with `single sketch curves`, as for a
  sweep or a revolve. Lead: where later extrudes only end at a face of that surface (`Mirror v6` of
  `OpenHornet Canopy Bow.f3z`, Extrude8, 9 and 10), it can be left out by name, their lengths being
  written; tried on that one sample, which SolidCraft refuses at OffsetFaces1.
- **An extrude of a face** (its profile is one face selection, FORMAT.md "A profile of
  faces") → two features: a sketch `NAME (face)` and the extrude `NAME` of it. The face
  is the one-face body its selection's copy leads to by its number (FORMAT.md "The roots"),
  when it shares a tag with the selection's recipe; else the only one the `.smb` keeps under
  the selection's tags: the face as it was picked. The sketch lies on a `custom` plane through a point inside that face whose
  normal (x × y) is the face's outward normal; it has no curves, only the link that
  projects the face at that point (`"links": [{"id": "j1", "kind": "project", "source":
  {"type": "face", "at", "body": ""}}]`), and the extrude's profile is that link
  (`{"type": "linked_faces", "links": ["j1"]}`): SolidCraft finds the face of the built
  body at the point and takes its outline, holes and all (docs/WORKING-NOTES.md "An
  extrude of a face"). The start and the extents are written as a sketch profile's ("What
  is written" above: a distance, `through_all`, a start offset, from a face, to a face,
  symmetric, two sides, tapers), with the face's outward normal in the place of the
  sketch's normal and the face's point in the place of its origin: `positive` is along the
  outward normal; by a distance that is the distance's sign,
  the header's direction is not asked (FORMAT.md "The direction and the side"); through all
  the header's direction has to be the outward normal or its opposite; a face it starts
  from or goes to has to be a plane parallel to the profile (`extrude-start`, `extrude-extent`:
  `face not parallel to the profile`, `face not planar`), but for the end of an extrude of one side ("An end on a curved or slanted face"), and the point of `from` lies 10 m along the face
  sketch's x. A join that takes whole bodies in names them as a sketch's does. The point is one
  inside the face's outline by even-odd, as far from every edge as can be found on a grid
  and beside the edges' middles (two thousandths of the face's size away from them, or in a long narrow
  face 0.45 of the smaller side of its box; an edge may lie a micrometre off the plane); the edges are sampled between their parameters
  (`brep::Edges`), arcs, ellipses and splines alike. Where an edge's parameters do not
  give its ends, only lines and arcs are taken, and only points outside the whole ellipse of
  every arc. A point on another face of the built
  body, or a face of another outline there, gives another solid: the check against the
  stored solids decides.
  - **The face as it was picked.** A later edit of an earlier feature changes the body's
    face, and the extrude keeps the outline it was made with. A history that gives other
    solids, or a face of which SolidCraft draws no outline (`has no closed profiles`, or on the plugin's route `projected face: ...` said of the sketch `NAME (face)`; `shoulder` of
    `ROBOTIC ARM.f3z`, Extrude5, whose drawn outline gives the stored solid), is therefore asked once more with the outline the selections' copies keep, drawn
    as plain curves in the sketch `NAME (face)` (`History::with_picked_faces`,
    `selfcheck::decide`); it is taken only when it gives the stored solids. Loss
    `face-outlines` (degraded): the outline follows no change of the body.
  - **A face of another component's body** (nothing before the feature in its own component
    makes a body, so a link would find no face; `link_1` to `link_6` of `ArmBot v1.f3d`):
    the outline the copy keeps is drawn from the start, the same loss.
  - **A face of a component that stood elsewhere** (the holder that names it has a transform
    that is not the identity, FORMAT.md "The holder's transform"): its point, its normal and its outline
    are carried by that transform and the outline is drawn from the start, the same loss,
    whatever body stands there (`WasteBoard` of `PrintNC-V3.0.f3d`; `Components` and `LEDs` of
    `Air_Quality_Sensor_Assembly.f3z`). Refused by name: `of
    components that stood apart`, `of a component that stood elsewhere, outline not
    read` (an ellipse's arc, a spline SolidCraft's sketch does not take), `of a component that stood turned, through all` (whose coordinates the
    direction is in is not shown).
  - **A hole that touches the outer edge at a corner** (FORMAT.md "Loops that touch at a
    vertex"): SolidCraft fills the holes of a linked face of this kind without a word
    (`docs/fusion/REFUSALS.md` "Builds, and is not the stored solid"), so such an extrude has the outline its
    copy keeps from the start, the same loss. A walk along the edges that comes back to a corner it
    passed has closed a loop; holes that touch only one another stay a link.
  **Several face selections** (FORMAT.md "A profile of faces", "Several faces") → the
  same two features, the one sketch with a link for each face (`j1`, `j2`, ...: the form
  SolidCraft saves for `solid.extrude {faces}`) on the plane through the first face's
  point, the extrude's profile all of them. Where not every selection's copy leads to its
  face, for each first entry of the selections' recipes the design must keep as many different one-face bodies under those tags as
  selections have it (a face kept twice, the same plane and edges, counts once): fewer
  or more is refused, since the picked ones would be a guess. Every face is planar with
  a point found inside it, and all lie in one plane with one outward normal, which
  the extrude runs along as one face's does.
- **Extrudes of faces that stay refused**: the names of `profile-faces` above. A face
  whose copy leads to a one-face body that shares no whole tag with the selection's is
  `face not stored`: such a face lies elsewhere than the rebuilt body (FORMAT.md "The
  roots"). A copy that leads to a planar face
  of a whole body, which shares a tag with the selection's, is used where the tags find no
  copy alone (`history::copy_in_body`; one selection only). SolidCraft finds no outline (`has no
  closed profiles`) where the rebuilt design has no such face at the point: `Extrude1` of
  `Closed_Exhaust_Plate_MM.f3d` and of `mockup.f3d`, `Extrude6` of `end effector.f3d`.
- **Fillet** → one fillet for each edge set (FORMAT.md "Fillet"), in the fillet's place
  and under its name (`Fillet1`, `Fillet1_2`, ... for several sets), the set with the largest
  radius first and sets of one radius as they stand (`history::largest_first`): Fusion blends all
  sets at once, and at a corner the smaller round runs on along the larger one, which has to be
  there (FORMAT.md "Fillet"). A history that is refused or gives other solids so is asked once more
  with the sets in the file's order (`History::sets_as_filed`; `Clamp` of
  `TinyEngineerBellButton.f3d` needed it before the sets were asked for as one feature, "A fillet
  or chamfer asked for another way"). `edges` as one point
  on each edge, the middle of the selection's copy of it (a straight edge: start + half
  the vector; a circular edge: the point at the middle angle; an edge on an ellipse: the
  point at the middle angle, its two directions being its axes; an edge on a spline: the
  spline's value at the middle of its start and end parameter, rational with its weights;
  the middle lies on no neighbour, also of a closed edge, whose ends are one point (no
  history with such an edge is confirmed by its stored solids yet: of 24 components where
  it was all that was not read one has no reference and SolidCraft refuses a fillet or
  chamfer in 23, not always the one with such an edge: larger than the faces beside its
  edges 15, a corner its blends do not build 3, a blend that fails 2, edges that are no
  longer there 2, an edge whose faces meet smoothly 1);
  cm × 10; a selection with
  several copies: each of them; a copy longer than its layout: its first bytes), `radius` as the
  parameter's name (a length in mm when the parameter is not written). The tangent chain
  is SolidCraft's default, on, also where F (a chamfer's B or L) is 0 (off): on and off are the same
  in every exact component tried but one. Off is asked for second ("A fillet or chamfer asked for
  another way"); loss `tangent-chain-default` (degraded), counted by
  edge sets. `overflow` is not written: the round rolls past a face
  narrower than itself (the document's default; written `keep_edges`, the 10 percent sample
  builds the same bodies, so what Fusion does there is not known). The copy is the edge as
  it was when the fillet was made:
  SolidCraft takes the edge nearest to the point, and the check decides. Copies that are the
  same are the pieces of one edge parted since (FORMAT.md "Fillet"): their points lie at 5 and 95 percent of
  the edge and evenly between, not all on its middle, which is on one piece or on none.
  `body` names the body the edges are of, since SolidCraft looks a point up among the bodies of
  every component: the one body record all the selections name (FORMAT.md "Fillet"), by the name its maker then
  gives it ("Bodies of a join or cut"). Not written where the body can have no name, where an
  earlier join took bodies in whole and it is not told which name is left, and in a file
  of one history with one body that nothing else names: the body keeps SolidCraft's name there. A name another
  history of the file has (each design of a `.f3z` numbers its bodies for itself) gets a
  number, `Body 3_2`, wherever it stands (`History::distinct_bodies`).
  **A picked face** gives the edges around the face kept for it, of whatever surface: behind
  the edges picked, a point on each, a straight edge its middle, another curve the point at the
  middle parameter; a seam and a cone's tip are none, an edge met twice is written once. The
  kept face is the record the `.smb`'s list has for the number of the pick's copy; it has to
  stand alone and to have a tag of the recipe's first entry. Where that finds none for a pick of
  the set, the tags do: the one face that stands alone under those of the first entry; where n
  picks of one set name the same tags, n different copies are needed and all are taken
  (copies with the same edges count as one). Loss `edges-of-faces` (degraded), counted by sets.
  The copy can be the half a face was before a Mirror that joins its copies to its body (FORMAT.md,
  the copies of picked faces): of a flat face square to such a Mirror's plane, on one side of it, with an
  edge that runs in it, that edge is left out and the others are taken mirrored too
  (`history::whole_borders`). For fillets and chamfers of one distance.
  **A full round** (FORMAT.md "Fillet") is a fillet of the two edges between its middle face and
  the sides, with the radius that touches all three as a number: w / (cot(a/2) + cot(b/2)).
  SolidCraft makes both rounds one cylinder and the middle face goes. Loss `full-round-fixed` (degraded).
  Of a flat end square to the axis between two cylinders the radius is half the wall's thickness.
  Refused: other faces, edges that are not two parallel lines, a side above the
  middle face (`full round of other faces`), a face of the pick that is not found.
  **A rule fillet** is a fillet of the copies its pick keeps, with its item's parameter as the
  radius, whether it has a set or not; loss `rule-fillet-edges` (degraded). A pick that keeps no
  copy is on every edge of the faces of its rule, when the rule is of the kind `0, 2`, as the
  model blobs keep these faces, in a body or alone (loss `edges-of-faces` too). Refused
  (`fillet-selection`): a face kept with two outlines (`several copies of the face`), one that
  is not kept or not read, and any other rule (`edge not stored`).
- **Chamfer** → one chamfer for each set, seldom more (below) (FORMAT.md "Chamfer"), placed and named as a
  fillet's sets are: `edges` and `body` as for a fillet, `distance` as the parameter's name (a length
  in mm when the parameter is not written), the tangent chain SolidCraft's default. Kind 2 adds
  `distance2`, kind 3 `angle`, but at 45° on edges whose two faces are not at right angles, or not told,
  `distance2` equal to `distance` (FORMAT.md "What the angle means"): edges of both sorts in one
  set are two chamfers. No face is needed when the two distances are equal, 45° among them: loss
  `chamfer-either-face` where every edge is written alike (degraded: another
  size may come out on the other face). Otherwise the first distance is on the face to the left
  of the edge, on the other one where the set's byte X is 1 (FORMAT.md "Chamfer").
  - The faces of an edge are the stored planes, round cylinders and round cones that hold the
    edge, first among those the recipe's entries name, then among all; for either the `.smb`'s
    faces, then those of the bodies kept with a history (`.smbh`). Of a picked face's edges
    all are looked at.
  - The chamfer's own face, a plane or a cone among the stored ones, says whether the corner is an
    outer or an inner one and has to agree with the rule. Where none is stored the corner is
    taken as an outer one; an edge whose faces are not told, or where the stored face disagrees,
    is taken as the others of its set when these are all alike. Both: loss `chamfer-face-assumed`
    (degraded, counted by sets); the comparison with the stored solid decides. No edge told, or
    others that are not alike: refused, `face of the first distance not found`.
  - Where the stored copies of a face do not agree on its outward side, or the chamfer's own face
    does not fit the normals so told, the signs are the ones that put that face's outward normal between
    the two; none or several that fit: the edge is not told.
  - SolidCraft takes as first the face with the larger z of its outward normal
    (`docs/WORKING-NOTES.md`): that one → no `flip`, the other → `flip: true`. With equal z its first
    is the face whose boundary runs against SolidCraft's own edge, taken to run upwards: the face whose
    boundary runs downwards; the other gets the sizes in each
    other's place (`distance` and `distance2` swapped; an angle a, only between faces at right
    angles, `distance` = d * tan(a), `distance2` = d). A level edge between such faces, or an angle
    between others: refused, `faces of equal height`.
  - **Which face SolidCraft takes first** at an upright edge the file does not tell: an edge that
    goes round the end cap of a level extrude or sweep runs down on one side. When a history with
    such a chamfer gives another solid, or SolidCraft refuses that chamfer, `model.edges` is asked for the body in
    front of it, the edges that run downwards take the sizes in each other's place (some of a
    chamfer's edges: a second feature `NAME edge 2`), and the history is asked for once more
    (`selfcheck::first_faces_as_built`). Nothing is asked where no edge runs down.
  - A set whose edges need different ones is several chamfers, one for each way, with the same
    parameters (`Chamfer1`, `Chamfer1_2`).
  - **The corner of three chamfers.** `corner: "chamfer"`, the flat face, is written for a chamfer of
    one distance and three edges or more whose header says 1 (FORMAT.md "A face at a corner");
    with fewer edges no corner exists and the key is left out. SolidCraft has the flat face for one
    distance only: with two, or an angle, it meets in its mitre, and a history with such a
    corner is not the stored solid. Version 0 and header 2 do not tell the corner: with one distance
    they are asked for with the mitre, and with the flat face when that gives another solid; loss
    `chamfer-corner-assumed` (degraded; with 2 always). Header 3, a blend SolidCraft does not have, is read
    where no three picked edges of all its sets meet: no corner exists, no key and no loss.
    - The key never costs a history: where SolidCraft refuses a chamfer with it, that chamfer is asked
      for without, before it is asked for another way (the way the mitre builds with is then tried
      with the key); and a history that does not give the stored solids with it is asked for once
      more with the mitre throughout. Loss `chamfer-corner-mitred`.
    - A corner where edges of different sets meet is not cut flat: each set is a feature of its
      own, and SolidCraft's corner is one feature's.
- **Combine** → `combine` (FORMAT.md "Combine"), in its place: operation 0 `join`, 1 `cut`, 2 `intersect`;
  `target` and `tools` the names of the bodies their records' extrudes gave; `keep_tools`.
  A **tool no earlier feature of the component made** (its record's maker is of another
  component, an earlier feature used it up, or its holder names no record) stands in front
  of the Combine as an import feature with the copy the component's `.smb` keeps of it (`NAME
  (tool)`, its body `Tool N` after its holder), moved by the holder's
  transform where that is not the identity (`NAME (tool) place`); loss `combine-tools`,
  degraded: it no longer follows what made it. So a component holds all it needs and is
  checked alone; SolidCraft 0.68.0 also combines across components, but refuses to use up a
  tool whose component is placed more than once. With tools kept the Combine keeps its own
  and a `remove` behind it takes out the foreign copies, which stand in their own component;
  a tool used up goes there by the RemoveBody the Combine names (FORMAT.md "Combine").
  A Combine whose result goes into a new component is that component's first feature
  (FORMAT.md "Combine"): its target stands in front of it as its copy like a tool (`NAME
  (target)`), under the name of the body record the Combine made, by which later features find
  it; where it made several, no later feature that names one is read. Such a component is a
  history without an extrude too, as one that starts from a base feature. Not built: a join
  whose bodies do not all touch, of which Fusion makes a body each and SolidCraft one body of
  separate pieces, with a warning (`BASE GEAR BOX v1` and `v2` of `ROBOTIC ARM.f3z`).
  Refused: a header that is not read (`combine-kind`);
  a target no earlier feature of the component made, a tool
  whose transform is no rotation with a translation, a GUID or a list in front without such a
  tool found (`combine-component`); a tool without a copy or whose copy is not read, a target that does not
  name one selection `9716F783` of one body record (`combine-body`); a body named twice or a target used up by an earlier Combine, a
  body whose maker gives it no name here (`body made by KIND`; an extrude, a revolve, a
  primitive, a Mirror, a pattern and an import feature do: a base feature's or a Form's body
  is named as for a Move, `history::name_imported`; confirmed: `Y 1610 Ballscrew` of `PrintNC V4
  Woodcutter V4.0.38.f3d`), and one of the several
  bodies of one extrude unless they are all among its tools (a join or a cut, kept or
  not: which is which does not matter; confirmed: `Rotating Platform` of
  `tangletron-3000.f3z`) or a join that keeps no tools takes them all
  (`combine-body`, with what). The bodies of one feature that a joining extrude made one
  count as that one, here and for a Move, a Mirror, the patterns, a RemoveBody and a Shell
  ("Bodies of a join or cut", rule 2).
- **A feature Fusion could not compute** (FORMAT.md "A feature's message", level 3, on the
  feature or on a Mirror's or pattern's result map; no sketch
  and no base feature) is left out, of whatever kind, read or not: it changed nothing. So is a
  Combine whose target Fusion lost. Loss `features-failed`; the check against the stored
  solids decides as for every history.
- **Move** of whole bodies → `move` (FORMAT.md "Move"), in its place: `bodies` the names
  of the bodies its selections' records name, and the stored motion (the matrix, whatever
  the kind) as a rotation about an axis through the component's origin (`origin` 0,
  `rotate_axis`, `angle` in rad) and then `translate` (the matrix's fourth column, cm ×
  10); SolidCraft's document takes no matrix. A body is named as for a Combine: the
  extrude that made it gets `body_names`, and so does the import feature of a base
  feature's body (its record names the timeline's body, the import feature holds the own
  body that names it). A Move given by distances or by an angle no longer follows its
  parameters (loss `move-fixed`, degraded; its parameters are not written and not counted
  as `parameters-of-sketches`). A Move without a stored motion moves nothing and is written
  so. A **MoveBody** is a Move. An **Align** is written the same way under its own name, and no longer follows what it
  laid on each other (loss `align-fixed`, degraded). Refused: a record that is not read, a
  matrix that is no rotation with a translation, and selections that
  name anything but one body record each (faces, sketch objects, components; `move-kind`
  with `record not read`, `not a rigid motion`, `of other than whole
  bodies`); a body whose record is not read, that a Combine used up, that no earlier
  feature of the component made, a base feature's body that is not among its own, one of
  the several bodies of one extrude that are not told apart ("Several bodies of one
  extrude") unless the Move takes them all, and a body made by
  anything but an extrude with the operation new body or a base feature (`move-body`,
  with what). No Move of the corpus copies a body; a copy is not known in the bytes, and
  the check decides as for every history.
  SolidCraft 0.68.0 imports a body whose edges lie off their faces but refuses to move it
  (`needs repair before it can be modelled`; `90065A113` of `Case_Revision 1 v19.f3d`, a base
  feature and 14 Moves, up to 0.027 mm off): the component stays its exact solid.
- **Scale** of whole bodies → `scale` (FORMAT.md "Scale"), in its place: `bodies` named as for
  a Move, `origin` the point that stays (cm × 10, fixed numbers), `factor` the parameter when it
  is one for all directions, else `factors` with the three. Refused (`scale`): `record not read`
  (another class version too), `factor not read` (no parameter, one with a unit, not above 0),
  `point not read`, `point of the kind N` (a point that is not in the component's coordinates, or
  not known to be), `of other than whole bodies`; and a body that is not named (`scale-body`,
  as `move-body`).
- **Split** by planes, planar faces or sketch curves → `split` (FORMAT.md "Split"), in its
  place: `body` the body's name (named as for a Move) and `body_names` the new pieces, named
  by the records the Split made, in the order SolidCraft makes them:
  - **Planes and planar faces**: each `{"type": "custom", "plane": {origin, x_dir, y_dir}}`
    **with the normal turned round**: SolidCraft leaves the name on the side the normal points
    to, Fusion the record on the other. A plane: x_dir = v, y_dir = u of its frame. A face:
    the plane of the copies kept alone that carry exactly its recipe's tags (only these look
    outward as the face was picked), against their outward normal. Both are moved by the
    transform of the tool's holder, always: it is the identity for the component's own. A body
    that is a sheet of one flat face, read from the copy the file keeps of it
    (`history::flat_sheet`), is a face in this. One
    is written as `plane`; several as `plane_trim.planes` in the file's order, which gives
    both programs the same order of cells.
  - **One straight sketch line** → the plane through it along the sketch's normal, the name on
    its left. Lines one behind the other → one such plane, the name on the right of the first.
    Parallel lines apart → one plane each, the name left of all.
  - **Other sketch curves** → `sketch`, `line`, `curves`, `whole_curves`, when they join into
    one run. SolidCraft leaves the name to the right of `line`. A closed run keeps the name
    inside: a member that runs clockwise is `line`. A bent open run keeps it right of the
    first curve picked, a single arc or spline left.
  - Where no curve gives the side (a circle: SolidCraft keeps the outside), **the names are
    exchanged**: every feature up to the Split calls the body by the new piece's name, and
    the Split's last piece gets the body's.
  - Several bodies by one plane or one run of curves → one `split` for each, with the record of
    the same place in the list, when there are as many records as bodies.
  - Losses, degraded: `split-fixed`, the cut no longer follows the plane, the face or the line;
    `split-sides-assumed`, the file does not show which piece keeps the name (the runs of
    several curves, parallel lines, a single arc or spline).
  - A later Combine, Move, Mirror, pattern or Split finds the piece by its record, and the
    other half as the body of its maker, where it takes that maker's bodies. A
    piece of a base feature's body counts as one for a pattern's axis. A Mirror or pattern
    that selects the Split itself is refused (`mirror-feature`, `circular-feature`). Joins,
    cuts, holes, fillets and chamfers behind a Split find bodies and edges by where they
    are, and the two halves share the plane of the cut: the self-check decides.
  - Refused, `split` with `record not read`, `body not found`, `no piece`, `several bodies`
    (another number of records than bodies, or several planes), `several tools` (curves
    beside planes or faces), `tool is a body` (no flat sheet: SolidCraft's split
    takes one face of a surface body, extended, and no solid), `plane not
    read`, `transform not read` (none, or no rigid one; no sample with a plane that is read),
    `face not read`, `face not planar`, `face not stored`, `several copies of the face` (in
    different places or looking opposite ways), `sketch curve not read`, `sketch curves not
    joined` (SolidCraft takes one chain only), `curves of several sketches`, `sketch of a
    component that stood elsewhere`, the reasons of a sketch that is missing, and a body as a
    Move refuses it (with the same words).
  - A plane that cuts a body into more than two lumps: which lump has which record is taken in
    SolidCraft's order, which is not always Fusion's (FORMAT.md). A history that is refused or
    gives other solids is therefore asked last with the new pieces in every other order, the
    list turned round first (`History::pieces_renamed`): of Splits with two to four new pieces,
    more than their planes, and of no more than 8 orders in all (`PIECE_ORDERS`), since each is
    one more opening. A piece SolidCraft makes
    beyond the named ones is another number of bodies and fails the self-check.
  - The byte that is probably "extend the tool" is not used: a plane has no end.
  - What SolidCraft's `split` takes and how it names the pieces: `docs/WORKING-NOTES.md`
    "Splitting and removing bodies".
  - Measured on 30 files that name one of the refusals above: `2307 MicroServo MG923B.f3d` (two
    planes), `Wheel` of `Top_Assembly_081426a.f3z` (two faces) and `MainBody` of
    `Carrot_Patch_V1.1 2.5kg version.f3d` (a line) keep their history; most others stop at the
    next reason. `endstop` of `uniDelta.f3z` and `Purge Bucket--Large Vertical` keep theirs with
    the pieces in another order. Read and not kept: `CrossArm v101` of the Carrot Patch and `Main body` of
    the Top Assembly (their base solid already fails SolidCraft's check, which then refuses
    the split); `torch extender` (a fillet behind a Split that is right).
- **SplitFace** → `split_face` (FORMAT.md "SplitFace"), in its place, one for each body: `faces`
  one point inside each face, found as an OffsetFaces' are, `body`, and the tool:
  - A plane, a planar face or one straight sketch line → `plane`, read as a Split's (loss
    `split-fixed`). A face as tool only with the file's "extend the tool"; a line without it only
    when it crosses the stored outlines of all the divided faces between its own ends, where the
    plane does the same.
  - Other curves of one sketch → `sketch` with `loops`. SolidCraft takes every curve of the
    sketch that is no construction curve: when the file picks some, a copy of the sketch
    (`NAME (split)`) has the others as construction curves. Open curves only with "extend".
  - One SolidCraft refuses because "the tool does not cross the selected faces", every feature
    before it standing, divides nothing: it is left out with that copy of its sketch and the
    history asked for again (loss `split-face-nothing`, dropped).
  - Refused (`split-face`): `record not read`, `face not read`, `tool not read`, `tool is a
    body`, `tool not extended`, `several tools`, `sketch curve not read`, and what a Split
    says of its plane and its curves. The self-check cannot see a wrong division (volume and
    area stay), so what the file does not tell for certain is refused.
- **Mirror** of whole bodies or of features about a plane → `mirror` (FORMAT.md
  "Mirror"), in its place. The `plane`: `{"type": "origin", "name"}` when the selection
  names an origin plane, else `{"type": "custom", "plane": {origin, x_dir, y_dir}}`: from
  the selection's frame (cm × 10), or, about a face, the plane of the picked face's kept
  copy, else (no copy, or none that is planar) that of the stored faces that
  carry the tags of the selection's recipe, with two directions across its normal (loss
  `mirror-fixed`, degraded: it no longer follows the construction plane or the face).
  Refused: `mirror-plane` with `plane not read` or `about a face: ...` and what an
  extrude to a face says (`face not read`, `face not stored`, `face not planar`, `face
  stored in several places`, ...).
  Of features, as SolidCraft saves `solid.mirror {features}`: `features` the ids of
  the features written for those it selects (their sketches left out), `bodies` empty,
  no `combine`: SolidCraft replays each step, a cut cuts, a join
  joins, a new body is one more body. Taken: extrudes, revolves, sweeps, pipes, lofts, ribs,
  webs, boxes, cylinders, spheres, tori and coils, fillets, chamfers, drafts, offset faces,
  holes and Combines, and a Mirror or pattern of features, which stands for its
  copies alone (FORMAT.md "Mirror"). Refused: `mirror-feature` with `feature not
  found`, `of another component` (a feature that is not one before it in its component),
  `copies of whole bodies` (a Mirror or pattern of bodies, beside other features or in anything but a
  rectangular pattern: what its copies are is not proved) or the kind of another feature (a modelled Thread, Shell, SnapFit, ...). The
  body its copy of a new-body step is has a name (`body_names`) when the features it selects
  made one body between them, as a new body, and the Mirror lists one record
  (`Repeated::one_body_each`; a pattern the same, one record for each copy). It has one too
  when the Mirror lists one record and repeats joins alone, with the fillets and chamfers on them
  (`history::joins_apart`): the copy touched nothing (Mirror 966 of `Gripper v0`, `Robot
  Assemble.f3z`). Otherwise which body is which is not proved, and a later Combine, Move or Mirror
  that names one is refused (`body made by Mirror`).
  Of whole bodies, as SolidCraft saves `solid.mirror {bodies}`: `features` empty, `bodies` the names of
  the bodies its selections' records name (named as for a Move). New bodies
  (the definition's byte 0, or none): `body_names`, one for each body, from the body
  records the Mirror lists, so that a later Combine, Move or Mirror finds the copies.
  Join (the byte 1): `"combine": true`, each copy joined to the body it touches; one that
  touches none is a body of its own in both programs, and `body_names` then names those
  alone, from the records the Mirror lists. Refused: a record
  that is not read, a Mirror of faces or of other selections (`mirror-kind`
  with `record not read`, `of faces`, `of selections that are not read`,
  `of a body that is not found`); another number of bodies made
  than mirrored (joined: more), and a body as a Move refuses it (`mirror-body`, with what).
  MirrorComponent (class `71BBEDD5`) is its own task, refused by the kind's name as
  every unread kind. Which copy is which record when a Mirror copies several bodies is
  taken as the order of the selections, not proved; the check decides.
- **RectangularPattern** of whole bodies or of features → `pattern` (FORMAT.md "RectangularPattern"),
  in its place, as SolidCraft saves `solid.pattern {bodies}`: `features` those
  written for the features it selects, their sketches left aside (as a circular pattern's), or `bodies`
  the names of the bodies its selections' records name (named as for a Move; where it selects
  Mirrors or patterns of whole bodies alone, the bodies those made),
  `body_names` one for each body record the pattern lists, and `pattern`: `{"type":
  "rectangular", "dir1", "count1", "spacing1"}` with, when the second count is above 1,
  `dir2`, `count2`, `spacing2`. `dir1` is the unit vector of the first direction's
  object, turned by the transform the object names (FORMAT.md "The direction's transform":
  24 components of two `PrintNC` files rebuild exactly so; a
  circular pattern's axis is carried by it too), `dir2` the definition's vector. A count and a distance are the parameters'
  names (the number when a parameter is not written). The distances are spacings when
  the definition's byte says so; extents are `"distanceN": "count_extent"` with
  `extentN`, and `spacingN` (a field the document needs) as `(extent) / ((count) - 1)`. SolidCraft takes no extent below zero: a negative extent is written
  positive along the direction turned round (`-name` when it is a parameter's name).
  Symmetric along a direction: `"alignment": "center"` (the first), `"alignment2":
  "center"` (the second), which sets the copies on alternating sides as Fusion does;
  with an even count one more on the side of the direction, in both. Fusion's symmetric extent is
  that of one side, SolidCraft's the whole: `2 * (extent)`. A count that is not whole is
  `round(count)`: SolidCraft refuses a part of an instance. The directions are numbers (loss `pattern-fixed`, degraded:
  they no longer follow the edge or axis). The copies stay bodies of their own; nothing
  in the file joins them. Refused: `pattern-kind` with `record not read`, `of faces`, `of selections that are not read`, `of a body that is not found`,
  `no copy left`, `parameters not read`, `count not read`, `symmetric with an extent and an even
  count` (no sample says what the extent spans), `no distance`; `pattern-direction` with `direction not read`, `no
  second direction` (a second count above 1 and a zero vector), `second direction not
  along its object` (the vector is neither the second object's direction nor its
  opposite: the first cannot be trusted then), `second direction not across the first`; `pattern-body` with `another
  number of bodies made than copies` and a body as a Move refuses it. Each copy
  has the name of its own body record (FORMAT.md "Which record is which copy"; a circular
  pattern's stand by key), so a later feature can name one copy of several. The feature's form is confirmed by SolidCraft opening
  it after a box (the centre of every body's box and the body count): one direction
  with a spacing, also a negative one; two directions; an extent, a negative one
  turned, two extents; `alignment` and `alignment2` with an odd count. Not confirmed
  that way: counts and distances as parameters' names, and a pattern in a component
  below the root. **A pattern or a Mirror of faces** is written as one of the features that
  made the faces, for each face the last one before the pattern that an operation in its
  tags belongs to, and every fillet, chamfer, pattern and Mirror of features whose operation is in them
  (`history::beside_maker`; without the earlier pattern the copies of a block a later join
  carried on are not repeated), in the timeline's order (FORMAT.md "The operations of a face"; loss `faces-repeated`, degraded:
  it no longer names the faces); a feature named among the faces stands for itself. Refused
  as `of faces` when a face's recipe is not read, and as a pattern of features when SolidCraft's does not take
  the maker. When the faces picked are only some of the holes of one cut, only these are
  repeated, as faces no feature made are, each with the size a thread set it to since
  (`history::held_faces`; R-Pattern3 of `YFrame`, `PrintNC V4 Metalcutter V4.0.39-B1.f3d`:
  one of the holes of `Extrude4`). With only some of another feature's faces the check
  decides. **Asked again with the faces themselves**: when that history is refused or gives
  other solids, each pattern of faces that has a point for every picked face from the model blob, no
  hole cut again, no instance left out and no body of its own is written as SolidCraft's
  pattern of faces, `"features": []` and `"faces"` the points (`History::faces_repeated`); it
  then counts no longer in `faces-repeated`. SolidCraft repeats no faces across a Mirror, and a pattern of
  faces cannot be repeated itself: a later feature that names it is refused and the first form's
  reason stays. Where the picked faces do not close a pocket or boss SolidCraft takes the
  faces that close it too and warns ("also copied 1 more face of the same pocket or boss,
  which the picked faces need to close"): no refusal, the bodies are compared (loss
  `pattern-faces-more`, degraded; `selfcheck::closes_the_rest`). `Component` of
  `Cable_Chain_Mounts_15mm.f3d`, `400x400umx400um_63.5_triangle_microwells v2.f3d` (1369 wells).
  **Faces no feature made** (an imported body's; FORMAT.md "The faces of a pattern"), when they
  are the walls, steps and floors of round holes: a sketch and a revolved cut of the hole's
  shape at each (`history::bores`), which removes nothing there, and the pattern or Mirror of
  those cuts (loss `faces-cut-again`,
  degraded). Refused as `of faces` when a face is not stored alone, is no whole wall with its
  material outside, or the walls about an axis do not follow each other. `X-LinearRail` of
  `FlangeCutter.f3z` rebuilds exactly so. The option is not
  understood and not refused. An instance left out is `skip`: `[[[0, i, j]], ...]`, i and j the
  steps along the written directions, from its key (FORMAT.md), and an empty name in
  `body_names`, where the second direction advances first; keys past the counts stand for
  nothing. The form is SolidCraft's own (`solid.pattern.rectangular {skip}` saved); `M6x12` and
  `M6x12 (4)` of `PrintNC V4 Metalcutter V4.0.39-B1.f3d` rebuild exactly with it (3 × 3, both
  directions symmetric).
  Refused for a pattern of features: `pattern-feature`, as `circular-feature`. A pattern of
  one instance in both directions makes no copy: left out and named (loss `pattern-of-one`);
  refused as `of one instance` when it made bodies all the same.
- **Edges with nothing to blend**: SolidCraft skips an edge of a fillet or chamfer whose faces
  meet tangentially already and warns ("N edges skipped: their faces meet tangentially, so
  there is nothing to blend"), where Fusion, whose fillet names whole tangent chains, says
  nothing. The warning refuses no history (`selfcheck::smooth_already`): the bodies are
  compared as always, and the features are named with SolidCraft's words, the skipped edges
  among them (loss `smooth-edges-skipped`, degraded).
- **Cuts that remove nothing**: SolidCraft builds a cut, a hole, a pattern or a Mirror whose
  cut (or some of whose copies) meets no material and warns ("the cut removes no material",
  "1 of 2 cut copies remove no material"), where Fusion says nothing. The warning refuses no
  history: the bodies are compared as always, and the features are named with SolidCraft's
  words (loss `cuts-without-effect`; `selfcheck::removes_nothing`). Nor does the remark on a
  pattern of a pattern or Mirror alone ("copies only the copies `P` made, not `F` itself ...",
  `selfcheck::copies_alone`), which is what Fusion's does. Any other warning beside them still
  refuses. When the solids are not the stored ones, the cuts through all on one side that
  removed nothing are asked for to the other side of their sketch (`History::cuts_turned`; loss
  `cut-other-side`, degraded): for those whose own faces do not tell the way (FORMAT.md "Through all").
- **Pieces a later feature joins, closed cavities**: SolidCraft warns too of a join with a
  piece that does not touch its body ("the joined piece doesn't touch `B`, so `B` is now in 2
  separate pieces") and of a cut wholly inside one ("the cut leaves a closed cavity inside
  `B`"). Neither refuses a history: where no later feature joins the piece the file has a body
  more, and where the file has no such cavity the volumes differ. The features are named (losses `joined-later`,
  `closed-cavities`; `selfcheck::pieces_apart`, `hollows`). Confirmed: `case bottom v6`
  (Extrude36, 38 and 39).
- **Cuts that take a whole body**: a cut that takes away pieces an earlier cut parted off is
  a warning in SolidCraft ("the cut removes all of `B`") and nothing in Fusion. It refuses
  no history: a body the file keeps would be missing, and the bodies are compared (loss
  `bodies-cut-away`, degraded; `selfcheck::takes_whole`). `Slider_bottom v6` of `Slider_bottom.f3d`.
- **Tapers that close early**: an extrude whose taper brings the profile to nothing before
  its distance ends there, in Fusion without a word and in SolidCraft with a warning ("the
  taper closes the profile 2.875 mm from the start, short of the 3.5 mm asked for"). It
  refuses no history: the distance stays the file's, with its parameter, and the bodies are
  compared (loss `taper-closes-early`, degraded; `selfcheck::closes_early`). Extrude6 of
  `latch_x2.f3d` (a cut of a circle of radius 2.875 mm, 45°, 3.5 mm).
- **CircularPattern** of whole bodies or of features over a full turn, or of two instances over any angle → `pattern` (FORMAT.md
  "CircularPattern"), in its place, as SolidCraft saves `solid.pattern.circular`: `bodies` the
  names of the bodies its selections name (as for a rectangular pattern) and `body_names`, body
  by body and instance by instance, an empty name for one left out; or `features` the
  features written for those it selects. `pattern`: `{"type": "circular", "origin", "axis",
  "count", "angle"}`, the axis the stored line (cm × 10, a unit vector; loss
  `circular-pattern-fixed`, degraded: it no longer follows the axis, edge or face), count and
  angle the parameters' names (the value when a parameter is not written), and `skip`:
  `[[[0, k - 1, 0]], ...]` for the suppressed keys k within the count. Refused: `circular-kind` with
  `record not read`, `parameters not read`, `count not read`, `count and instances differ`
  (fewer keys than instances, or other keys), `part of a turn` (three instances or more; of two the second stands the
  whole angle on, in SolidCraft too), `of faces`, `of selections that
  are not read`; `circular-axis` with `axis not read`; `circular-feature` with `feature not
  found`, `of another component`, `copies of whole bodies`, or the kind when a feature is none
  that a Mirror takes (above); `circular-body` with `another number of bodies made than copies` and a body as a
  rectangular pattern refuses it. A later Combine, Move or Mirror of a body that a pattern of
  features made is refused (`body made by CircularPattern`) unless the copies have names
  (Mirror, above). The option is not understood and
  not refused, and an axis taken from another component can be in that component's coordinates:
  the check decides.
- **Hole** → one hole for each of its points (FORMAT.md "Hole"), in the hole's place,
  under its name (made unique: `Hole1`, `Hole1 (2)`, ...): `position` the point (cm × 10;
  with a second point the place on that one's axis in the plane of the first; with placement 2 the point that has the two distances from the two edges and is nearest
  to the stored one, which it is itself when it has them),
  `direction` against the normal of the hole's plane, or along it where the hole says so,
  `diameter` and, where the hole has
  one, `depth` as the parameters' names (a length in mm when a parameter is not written);
  without a depth item the distance from each point to the plane of the face the hole names, as a
  length and with a flat end (`history::hole_end`, `depth_to`; loss `extrude-to-face`, degraded),
  plus radius · tan(lean) where the face leans, so that the whole circle is past it; no
  `depth`, through all, when it names a body or nothing, or a face that is not found, not
  planar, leaning 45° or more or not ahead of it: the check decides. With a depth or a counterbore
  `measure_from: "position"`: Fusion counts from the point, also where it stands in the air above
  the face (the wallet's `Hole2`, at z 7.62 mm where the surface is at about 5.8), SolidCraft
  otherwise from where the axis enters the body. A hole whose wall the file keeps longer than
  its depth (a counterbored hole's from the bottom of its counterbore), with an end that is not
  flat, a curve or several faces (FORMAT.md "Hole", the table), is written without one, each of its
  points alone: through all (loss `hole-through`, degraded; it no longer follows its depth). The check
  decides. The form: shape 0 → `simple`, or `drilled`
  with `tip_angle` when the hole has a depth and its tip angle is below 180°; 1 →
  `counterbore` with `cb_diameter`, `cb_depth`; 2 → `countersink` with `cs_diameter`,
  `cs_angle` (both with `tip_angle` under the same condition). A hole shallower than its
  countersink is written with the cone's own depth, (`cs_diameter` − diameter) / 2 /
  tan(`cs_angle` / 2), as a length and with a flat end: SolidCraft ends the cone at the depth
  (6 mm at 60° on 1 mm, 2 mm deep: 37.576 mm³ where the whole cone has 48.746; with the
  cone's depth 48.746). SolidCraft's hole has
  these meanings (the depth is the full diameter's, the angles are full angles:
  `docs/inventor/MAPPING.md` "Hole"). A clearance hole is its diameter; its standard,
  fit, size and fastener are texts nothing follows and are not written. A tapped hole's
  `diameter` is the minor diameter of its thread as a length (loss `hole-tapped-fixed`): the
  stored bore has it, not the hole's own parameter. Its thread is a feature of its own behind
  it ("Thread" below), which then sets no size: the bore has it. The point and the normal are
  carried by the transform their objects name (FORMAT.md "Hole"); one named and not read
  refuses the hole. The bodies it
  drills (FORMAT.md "Hole", the last holder) are its `participants`, named where the component has
  another body at that step, as a cut's are ("Bodies of a join or cut"); where they can have no name,
  and for class versions 3 and 4, every body under it, and the check decides.
- **MoveFace** → `transform_face` (FORMAT.md "MoveFace"), in its place, under its name (made
  unique). SolidCraft's Transform Face takes one face, named by a point on it and by its body's
  name (required), so a MoveFace becomes one feature for each face it changes (`MoveFace1
  (1)`, `(2)`, ...; loss `faces-one-by-one`, degraded). A face is found as an OffsetFaces' is.
  - **Only the part of the motion that changes the face is written**: of a plane the part
    along its normal, of a round cylinder the part across its axis; a face the motion leaves
    as it is gets no feature. A turned face turns about its own point (`origin` = the point)
    and goes on along its new normal: with a far origin, or a shift sideways, SolidCraft refuses.
  - **The foremost along the motion goes first**: of the two walls of a slot the one ahead has
    to make room, the other order is refused.
  - **A plane with a chamfer around it that moves along the axis of both** (the end of a
    screw): one face at a time is refused when the shift is longer than the chamfer. The plane
    alone, moved into the material past the chamfer, takes the chamfer away; so it goes there
    first (1.25 times the chamfer's depth; at once to its place when that lies deeper), then to
    its place, and a `chamfer` of the same size is made at the new edge (loss
    `chamfers-made-again`, degraded, in the place of `faces-one-by-one`). At another angle than
    45 degrees it has two sizes, the first on the face whose normal has the larger z (Chamfer):
    told only for an axis nearer to Z than 45 degrees, else each face goes by itself.
  - **A body an earlier cut parted**: SolidCraft leaves one piece the name and calls the other
    `NAME (1)`; for a moved face the piece is not told. When SolidCraft finds no face at the point on
    `NAME`, the design is asked for once more with these faces on `NAME (1)`, and that is kept
    only when all of it builds (`selfcheck`, `on_the_other_piece`; `70-1174 v5` of
    `Micro Class Drone.f3d`). Not when SolidCraft's first refusal is of another feature: what
    stands before the moved faces is the same, and it would refuse it again.
  - **A history of more than 16 moved faces** is asked for up to the first of them before the
    whole of it: SolidCraft tries every one after the first is refused, each at the same cost
    (232 of `Cable Zip Tie Plate` in the `PrintNC V4` files: 220 s). Refused there, and not
    for a face not found, the history is refused; the command line's message then names that
    feature alone.
  - **A history of two coils or more** (threads) is asked for up to the second, without it,
    before the whole of it, by the same rule: a coil joined to a body or cut from it costs
    SolidCraft more than the rest of the part (`SFU1204` of `CNC-Router v34.f3z`: its
    `Flächen versetzen1` is refused in 2 s, the whole history takes minutes and over 7 GB).
  - **One that changes no face** (no motion stored, or each face only shifted along itself) is
    left out and named (loss `faces-not-moved`); the check against the stored solid decides.
  - A MoveFace by distances no longer follows them (`move-fixed`).
  - Refused, `move-faces`: `record not read`, `not a rigid motion`, `face not read`, `face not
    found again`, `face on a surface not read`, `body not found`.
  - Not built by SolidCraft: faces that move together and touch each other in another way, such as
    several holes in one step (`BKHM15_BF15_Risers_and_Stepper_Plates.f3d`: "a gap in its
    offset's loops cannot be bridged"), and faces of an imported body whose edges lie off
    their faces (`Cable Chain Support` of `Cable_Chains_24mm_holes.f3d`).
- **OffsetFaces** → `offset_face` (FORMAT.md "OffsetFaces"), in its place, under its name
  (made unique): `faces` one point inside each picked face as it was before the feature,
  `distance` the parameter's name (its value with its sign, in mm, when the parameter is not
  written), `body` as a fillet's, and behind a join that took bodies in whole also when no
  join before names this body, `component`. A face can lie in one place with another body's, and SolidCraft takes the first body the point lies on (`Microfluidic.f3d`: a side of the insert on the
  frame's cavity wall). Both programs count along the face's outward normal; a distance
  of zero is written and moves nothing. A tangent neighbour that is not picked (a fillet)
  moves along in both.
  - Behind a SplitFace an OffsetFaces of several faces is one feature for each (`OffsetFaces1
    (1)`, `(2)`, ...; loss `faces-one-by-one`): SolidCraft refuses the four pieces of a box's
    sides at once ("not a manifold solid") and builds the same solid one by one.
  - An OffsetFaces of the faces of several bodies is one feature for each body (`OffsetFaces1 (1)`,
    `(2)`, ...; loss `offset-by-body`), where each body has a name of its own: SolidCraft
    offsets the faces of one body at a time (the idler blocks of
    `Prusawire.2026.R1_Modeled_Belts.f3z`: "no face at" for the second body's).
  - A face is the one its selection's copy leads to by its number (`copies_of`, as a fillet's:
    FORMAT.md "Which copy is the picked face"). It must stand alone and share a tag with the
    recipe's first entry. When one selection of the feature has no such face, the tags
    decide for all of them: the copies the `.smb` keeps alone under exactly those tags (as a
    profile's face, `kept_face`), as many different ones as the feature has selections of
    them (copies with the same edge middles are one).
  - The point (`deleted_point`, a DeleteFace's and a Draft's too): of a plane a point well
    inside its outline (`inside_face`); of a cylinder that is a whole band between two circles
    about its axis, half way along and away from the seam; of a cylinder between two arcs
    about its axis and two lines along it, the middle of the patch; of any other cylinder, a
    round cone, a torus, a sphere and a spline surface the point "DeleteFace" below tells;
    of a whole sphere, which has no edge, any.
  - Refused, the component its exact solids (`offset-faces`): `record not read` (the record,
    or a distance that is no length parameter of role `distance`), `face not read` (a
    selection without a recipe), `face not stored`, `no copy of the face alone`, `fewer
    copies than faces`, `several copies of the face` (by the tags alone which is the picked one is not told;
    but when one selection has several copies in one plane, facing one way, a point well
    inside all of them is taken: it is on the face whichever it is),
    `face on a surface of another form`, `face on a surface not read` and `no point found on
    the face` (DeleteFace), and of a plane `face without edges`, `face with an edge not read`, `face with an edge off
    its plane`, `face with a spline edge`, `no point found inside the face`.
  - What SolidCraft builds, measured headless on real components: the moved faces stand
    where the stored solid has them, and the volume changes by area × distance. Two faces
    of a step, 2 × 37 × 21 mm by -0.15 mm: -233.1 mm³ (`BF12 Block` of `PrintNC-V3.0.f3d`);
    the eight sides of an octagon 1.8 mm high from apothem 9 to 8.875 mm: -13.3273 mm³
    (`Logo Inlay` of `EnderWire-Open-Initial.f3z`); six walls of a pocket by 0.03 in and
    -0.005 in, each then at the stored solid's place (`F-L3` of `Sesame-Micro.f3z`). All
    three keep their solids for another feature (a cut that leaves a sliver body, a
    chamfer SolidCraft builds on 8 of 24 edges, features the history does not hold).
  - SolidCraft refuses some offsets it is given, a rebuild error, so the exact solids:
    "the offset is refused at face 0: how far its neighbours extend to meet it has no
    certified bound" (a side face under a filleted edge, `Plug` of `Shifter_Cover_single.f3d`), "a
    blend on a moved face could not be taken off" (`ESP32_TouchDown_Case_with_Grid.f3z`),
    a face moved in by the body's thickness. "no face at [x, y, z]" says that the body is
    not there as Fusion had it: features before the offset are missing or differ (`Generic
    30mm wide` of `bike mount v4.f3d`, whose body other components' features made).
  - A face is named by a point, which SolidCraft finds among the bodies of every component:
    the solids of the other components are opened with such a history
    (when they are many, after the histories stood without them), and when the placed
    bodies differ the
    component gives up its history as "When the history is the component" says.
  - Also refused or built otherwise by SolidCraft: the "no certified bound" of a whole sphere
    whose body other faces cut and of faces between fillets (`Ball` of `Device Stand.f3d`, three
    components of `tangletron-3000.f3z`); "the surface of a face moved by 2 collapses onto its
    spine", where Fusion lets the fillet's face vanish (`WheelRight` of `Robotito v3.f3z`). A
    chamfer beside a moved face stays where it is in SolidCraft and moves along in Fusion
    (`history-differs`: 30532.13 for 30518.37 mm³, the lamp housing of
    `TechCNC_AP4060_25052026.f3d`); lead: the chamfer's face as a second offset by
    distance × sin of its angle, not tried. A sphere standing alone is moved exactly
    (radius 3.5 to 3.7 mm, the stored 179.594 and 212.175 mm³: `SteelBall` of `Orbiter Toolhead
    Sensor Mount v3.f3d`, the feature alone; the file itself is TIMEOUT).
  - Measured (whole corpus, reading only): OffsetFaces refuses 11 components of 10 files, none
    held by it alone: `face not stored` 8, `no point found inside the face`, `face not read` and
    `face on a surface of another form` 1 each. Of the 21 components last read
    (curved faces and patches) SolidCraft gives none its history: 7 stop at the offset or after
    it as above, the others at another feature or a body left out.
- **Shell** → `shell` (FORMAT.md "Shell"), in its place, under its name (made unique):
  `faces` one point inside each removed face, found as an OffsetFaces' are, `thickness` the
  parameter's name (its value in mm when the parameter is not written), `direction: outside`
  for an outer thickness (inside is SolidCraft's default), `tangent_chain: true` when the
  record's byte is 1, `component`.
  - A Shell of bodies opens no face: one closed `shell` for each body, with `faces: []` and
    `body`, the body's name as a RemoveBody finds it. Faces of several bodies: one `shell` for
    each body. A shell with faces has `body` too where that name is found: by its points alone
    SolidCraft also finds a body of another component that lies there and refuses ("the picked
    faces are on more than one body": `FlangeCutter.f3z` `X_CableChainTest v4`, `Cover`).
  - Refused, the component its exact solids (`shell`): `record not read` (or a thickness that
    is no positive length), `face not read`, `body not found`, the reasons of a named body
    (RemoveBody) and of a point on a face (OffsetFaces, but planes, whole bands and patches
    only: `face neither plane nor cylinder`, `cylinder of another outline`), and `walls on both sides`:
    SolidCraft's `direction: both` puts half the thickness on each side (measured on a box:
    1 mm gives 0.5 mm out), so unequal walls have no form. Equal ones would be `both` with twice
    the thickness; the one Shell that has them (`Halo Controller v137.f3d` 6361) stands behind
    other features, so it is not written unchecked.
  - What SolidCraft does not build as Fusion: a Shell takes away a wall of an earlier one that
    is as thick as its own, where Fusion keeps it (`square_triple_2mm_ v2.f3d`,
    `history-differs`); "shell: a wall of 2.5 mm does not fit: the walls offset from this body do
    not close into a solid; a wall of 1.25 mm builds" for `Top Cover` of
    `Security+Camera+IND (1).f3d`, whose stored solid has that wall.
- **DeleteFace**, **RemoveFaces** → `delete_face` (FORMAT.md "DeleteFace"), in place, under its name
  (made unique): `faces` one point on each picked face as it was before the feature, `grow:
  true`, `component`, and `body`, the body's name as a RemoveBody finds it, where it is
  found. SolidCraft closes the gap with the neighbours as Fusion does (no `heal: false`,
  which leaves an open surface body), and `grow` takes with a picked wall the rest of a hole
  or a boss that loses its place, as Fusion does. The record holds no option.
  - **A flat face that goes with a picked one.** Fusion takes a picked wall of a notch away with
    the wall opposite; SolidCraft's `grow` does not when a cylinder stands beside the picked
    plane, and refuses ("healing this selection requires planar neighbours to close the gap"). Then
    `selfcheck::deleting_beside` lists the faces and edges of the body before the feature and
    asks with one more flat face that shares an edge with the refused one, each in turn, then with
    all of them (at most 4, `FACES_BESIDE`; more, and nothing is asked). The first that builds is
    kept, the solids are compared all the same; loss `delete-face-more` (degraded), counted by
    faces. `new pipette holder v18`, DeleteFace1: a V notch in a bore of 2.375 mm, exactly the
    file's 7275.9186 mm³.
  - Faces of several bodies: one `delete_face` for each body. SolidCraft wants the faces of
    one feature on one body and without `body` takes the body its first point lies on.
  - A face is found as an OffsetFaces' is. The point of a plane, and of a cylinder that is a
    band or a patch, as there. Of any other cylinder, of a cone, round or elliptical,
    of a torus (one that cuts itself from tip to tip), of a sphere cut by an edge and of a spline surface
    (`curved_point`; a spline surface in its own two parameters, `Chart`): from the middle of a border edge along the surface into the face, which lies on the left of
    its loop (FORMAT.md "DeleteFace"), half way to the next border met, to the cone's tip,
    to the sphere's pole, to the spline surface's end or once round; of up to 16 such points the one farthest from every
    border, more than 1e-3 mm. On a cylinder, a cone and a spline surface that is open one way
    a point counts only when the borders between it and the far end along the axis, or that
    way, are odd in number. A border that runs round many times (a thread's) is looked at in
    every turn that the borders stand apart.
  - Refused, the component its exact solids (`delete-face`): `record not read`, `makes
    bodies` (faces that parted a body: which body is which is not read), `no holder`, `face
    not read` (no list of selections), the reasons of a picked face and of a point in a
    plane (OffsetFaces), `face on a surface not read`, `face on
    a surface of another form` (none with a size), `no point found on the face`, `plane among curved faces`
    (next).
  - **A plane among curved faces** (`no_plane_closes`): a picked plane with a spline face beside it,
    no plane beside it and no other picked face beside it. Each neighbour's surface must be
    known (FORMAT.md "DeleteFace"); one that is not found may be a plane, and the feature is
    written. SolidCraft never closes such a gap, and on a body of many spline faces it works
    minutes before it says so. Evidence, designs of our own on 0.68.0: the floor of a pocket
    and the top of a boss with a wall of one spline and a cylinder, bosses and pockets on
    a cylinder with walls of splines, are all refused ("requires planar neighbours to close
    the gap"). A spline face beside the plane is not enough: the end wall of a plate between a
    spline side and a flat one, or between two spline sides, with the plate's flat top and
    bottom beside it, is closed by extending the splines. A cylinder alone is not either:
    `grow` takes the floor of a round hole. Over the corpus (reading; not
    `DECODE_Differential_Turret_Fusion360.f3z`, a TIMEOUT) the rule meets two components, the
    gears of `Claw2D2 v41.f3z`, neither of which had a history; the other DeleteFaces of a
    plane beside a spline face (4 components of `Left Finger BioMech Prosthesis V2 beta.f3d` and
    `Prusawire.2026.R1_Modeled_Belts.f3z`) are read as before.
  - What SolidCraft builds: holes, bosses, rounds and chamfers of own solids
    (docs/WORKING-NOTES.md "Features"), and `Pen Tip Add Features.f3d`, four features of
    one torus each on a derived base feature's body, exactly the stored solid.
  - **SolidCraft closes fewer gaps than Fusion**, a rebuild error each, so the exact solids:
    "face 2 (a plane), borders face 1, a cylinder [or: a free-form (spline) face]: healing
    this selection requires planar neighbours to close the gap" (`Sun gear`, `Planet carrier`
    of `Final gear box for robotic arm base.f3z`; `TechCNC_AP4060_25052026.f3d`), "face 38 (a
    cone), borders face 40, a cylinder: to remove a tangent chain of rounds, select all the
    round faces" (`BF15` of `BKHM15_BF15_Risers_and_Stepper_Plates.f3d`, `[a]_XY_Right_D2F`
    of `xy_joints.f3d`; a cylinder beside a spline face: `OpenEarable ExG Earplugs.f3d`),
    "face 142 (a free-form (spline) face) ends in face 1, the corner of a round made after it"
    (`M5 Heat Set` of `xy_joints.f3d`), "the neighbouring faces do not close the gap" (`CameraHold v0` of `entire assembly
    v5.f3z`), "the gap left by face 30 cannot close: no neighbouring plane extends across
    it" (`BF15`), "a corner of face 89 touches a face that cannot move" (`HM15-57` of the
    BKHM15 file).
  - A face is named by a point: the solids of the other components are opened with such a
    history, as for an OffsetFaces.
  - Measured on the 86 files with a DeleteFace (225 components with one; reading only): 40
    components of 27 files have no reason left; 60 are refused by a DeleteFace (6 by it
    alone), in components: a spline surface 40 (its point is found since: below), a surface of another form 11 (its point is found since), a surface not
    read 8, an edge off its plane 8, no point inside 4, no point on the face 3, makes bodies
    3, face not stored 3, face not read 2, a spline edge 1, record not read 1; 125 by other
    features alone. Checked, 26 of the 40 in 17 files: SolidCraft builds exactly the stored
    solids from 7 (`Pen Tip`; `Soft Jaw Float Blank` of `Caliper - Back - Setup.f3d`; `DC
    Keystone & Screw Terminals Cover` and `Solid KO Filler` of
    `DIY_Electronics_Cabinet_v68.f3d`; `TramPlate` and `Centre Line Marker` of
    `PrintNC-V3.0.f3d`; `Steering_HexAdapterFrontWheel(6mmx12mmhex) v8` of `Full Kit Rev2
    Assembly.f3z`); 14 it does not build, 13 of them for a DeleteFace it refuses as above
    (also `X-SlidePlate` and `POT` of `FlangeCutter.f3z`, `Z Motor Mount` of
    `PrintNC-V3.0.f3d`, `Z 1204 Ballscrew` of `PrintNC V4 Metalcutter V4.0.39-B3.f3d`, a
    cone beside a cylinder), `Z_Stepper_Right` of `z_mounts_front.f3d` for fillets and
    chamfers; 5 have a stored solid SolidCraft does not confirm (three are `BF12`). Not
    checked, 14 components: `MPX_Electronics_Cabinet_v29.f3d` and `RCM_f360_archive.f3z`
    (SolidCraft's process ended at the check's cap of 4 GB), five more PrintNC V4 files with
    the same `Z 1204 Ballscrew`, and three files of 166 to 354 MB.
  - The point on a spline surface, measured on 54 files of up to 60 MB with a refusal by
    such a face or by no point (reading only): the 32 components with a DeleteFace and the 12 with an extrude's end
    refused for it are refused for it no more, 5 components are newly read, none is lost.
    SolidCraft builds two of those DeleteFaces (`DeleteFace3` and `DeleteFace4` of `Flip Chip
    Tabs.f3d`) and none of the 5 components whole: each has another DeleteFace it refuses as
    above.
- **Emboss** (FORMAT.md "Emboss") on a flat face along its sketch's plane → `extrude` that
  starts on that face, the same shape: a join out of the body, or a cut into it for a depth
  below zero (Deboss), with the depth as a parameter. Loss `emboss-extruded` (degraded).
  - **Round a cylinder** (`Feature::Emboss`) → SolidCraft's own `emboss`, `mode` `deboss` for a
    depth below zero. It wraps as Fusion does only from a plane that touches the wall
    (WORKING-NOTES.md), so the profile goes into a copy of the sketch, "`NAME (sketch)`", in the
    sketch's plane moved along its normal until it touches (a text's outlines are moved
    themselves; no copy where the plane touches already). Loss `emboss-wrapped` (degraded).
    `emboss` finds its wall only by SolidCraft's name for it: `F<id>:side` of the one Cylinder
    primitive about that axis that made the body.
  - **The face** (`history::embossed`): Fusion names all faces that go on smoothly from the
    picked one. The one named, or of several the only flat one along the sketch's plane with
    all of the profile over it.
  - **A sketch text** is drawn from the faces the Emboss made, as an extrude's (loss
    `text-outlines`; `history::text::embossed`). The numbers of its side walls run on through
    the body: a text is whole when they follow one on another, wherever they start, or with a
    region for each character. Round a cylinder it is refused: its faces are not flat.
  - Refused (`emboss`): `on a curved face` (any but the outer wall of a round cylinder), `wall
    not named` (no such Cylinder: an extruded circle's wall is `F<id>:side:c<curve>`, not
    written yet), `on a slanted face` (also a cylinder that does not lie along the sketch, or
    that the sketch cuts through the axis), `face not told` (none of several, or two, under
    the whole profile), `face not read`, `face not stored`, `moved on its face` (a distance or
    an angle that is not 0: no sample), `of several bodies`, `record not read`.
- **Rib** (FORMAT.md "Rib") → `rib`: the sketch, its `curves` in the file's order, the thickness
  as a parameter, `whole_curves`. SolidCraft too puts half to each side of the sketch and fills
  to the next face on the body's side; `flip` is not written.
  - Refused (`rib`): `drafted or rounded` (an angle or a radius that is not 0), `sketch curve
    not read`, `record not read`; a sketch that is not read is `profile-sketch`.
  - **Web** (FORMAT.md "Web") → the same `rib` with `web`, `normal` and `copies_keep_side`, its
    curves those of all holders. Refused (`web`) for the Rib's reasons.
  - SolidCraft 0.68.0 ends a rib at the faces of other components' bodies too, each taken in its
    own component's space; `participants` changes nothing. Of copies of one part with a rib
    (`PLA-spacer 1 Y` of `CNC-Router v34.f3z`) only the first in the design is then built as
    alone; the check finds it and the others open as their exact solids.
- **SnapFit** (FORMAT.md "SnapFit") → the features it consists of, at each of its points: a hook is a
  sketch and an `extrude` that joins (`NAME hook outline`, `NAME hook`), a groove two sketches and two that
  cut (`opening`, `pocket`). Every size of the sketches and extrudes is the file's parameter, so the
  features follow it. SolidCraft's `plastic.snap_fit` is another shape (a catch square to its arm, no flat
  tip, no groove). Loss `snap-fit-as-features`.
  - Refused (`snap-fit`): `tapering width`, `root blend` (no sample), `sizes not known` (they leave no
    such outline), `point not read`, `body not found`, `of several bodies`, `record not read`.
- **Draft** → `draft` (FORMAT.md "Draft"), in its place, under its name (made unique):
  `faces` one point on each picked face as it was before the feature, found as a
  DeleteFace's; `angle`; `neutral` a custom plane through the point of the Draft's plane
  with its normal m; `pull`; `component`; and `body`, the body's name as a RemoveBody finds
  it, where it is found.
  - **m**: of a planar face its outward normal, read from the copy the selection keeps of
    the face (moved by the holder's transform when that is not the identity); with no copy
    the face as a Mirror's plane finds it, its side that of the stored faces that carry its
    tags. Of a construction or origin plane its frame's u × v.
  - **The pull is not m.** Fusion turns a face's outward normal n by the angle toward m
    about the line the face meets the plane in. SolidCraft turns it toward the pull about
    the same line, and wants the pull along every drafted plane and along a drafted
    cylinder's or cone's axis. So the pull written is m laid into the face, the unit of
    m − (m·n)·n, the same turn for a face that stands on the plane and for one that leans;
    for a round cylinder or cone whose axis is along m it is m.
  - **The angle**: the parameter's name, `-NAME` where the record flips it (the angle in
    degrees with that sign when the parameter is not written). Roles `Angle1` and `Draft`,
    not zero, below 90°.
  - One `draft` for each body and, of a body's faces, for each pull: walls that stand on
    the plane share m, a wall that leans has its own. The points of all of them are taken
    before the feature; a face a draft before it moved off its point is caught by the
    comparison only.
  - Refused, the component its exact solids (`draft`): `record not read` (the record, a
    setting of the sides other than 1 or 3, an angle's parameter of another role or unit, 0
    or 90° and more), `two angles` (sides 3: what the second angle turns is not proved on a
    solid), `plane not read` (no selection, several, or of another class), `plane: ...`
    with the reason of a Mirror's plane or `face stored with either side outward`, `face
    not read` (no list of selections; a selection of the older form without a recipe), the
    reasons of a picked face and of its point (DeleteFace), `face along the plane` (no line
    to turn about), `axis not along the plane's normal`, `face neither plane, cylinder nor
    cone`, `face told two ways` (a point on two picked faces that turn toward two
    directions), `face not found again`.
  - Not read: the tangent chain (FORMAT.md "Draft", the byte that is 0 once; SolidCraft's
    draft has no chain, each face is picked).
  - What SolidCraft builds differs nowhere it builds: it refuses a plane the pull is not
    along ("a drafted plane is not parallel to the pull"), a cylinder or cone across it ("a
    drafted cone or cylinder's axis is not along the pull"), a cone that would close ("a
    drafted cone would close within the face") and the face of a fillet picked alone
    (docs/WORKING-NOTES.md "Features").
  - A face is named by a point: the solids of the other components are opened with such a
    history, as for an OffsetFaces.
  - Measured on the 18 files with a Draft up to 20 MB and `Assembly_2.f3z` (27 components
    with one), command line and plugin alike: 9 components have no reason left, and
    SolidCraft builds exactly the stored solids from 7 (`258 1200mAh lipo.f3d`, a Draft
    of 45° flipped and one of −45°; `5-2 Exercise file.f3d`; the screws `Raised Cheese
    Head Screw DIN 7985` of `Empty.f3z` and, three times, of `Main.f3z`, four faces about
    a construction plane; `Cheese Head Screw BS EN ISO 7048` of `Assembly_2.f3z`), the
    first three files whole. In `z_joint_upper_x4.f3d` and
    `z_joint_upper_hall_effect.f3d` both Drafts give the bodies of the file's own steps
    and a fillet behind them is refused ("the fillet is larger than the faces beside its
    edges allow"). 8 are refused by a Draft: `face not read` 3 (`3-8 Sample File.f3d`,
    `324 NEMA-17 Stepper Motor.f3d`), `two angles` 2 (`Voron_Design_Cube_v7.f3d`), a Draft
    in a Mirror 2 (`6114 USB Solar Charger Case.f3z`) and in a pattern 1 (`Tapered Impeller
    - Challenge.f3d`); 10 by other features alone. `End Cap` of
    `EnderWire-Open-Initial.f3z` is read too and meets the same refusal of a fillet (its
    Draft was not compared with the file's steps).
- **Thread**, modelled (FORMAT.md "Thread") → for each of its faces the size as for a
  cosmetic one (`NAME (size)`) and then its groove as a body of its own, cut out of the
  thread's body: a `coil` `NAME groove` of the groove's section, a pitch longer at each end;
  a ring `NAME length` (extrude) over what the thread covers, at the end of the face it
  names; their intersection (`NAME (ends)`), which gives the groove its flat ends; the cut,
  under the thread's name.
  The face's ends are those of a stored copy of the thread's size, else those before the
  thread, each moved along a stored cone it borders on (a chamfer) to the new radius. A face kept from
  before a chamfer ends at that chamfer's cone (`ThreadTurn::end_at_chamfers`).
  A tapped hole's thread that names the body and no face takes the walls its hole made
  (`grooved_walls`): the cylinders of the minor diameter at each of the hole's points, from the first arc to the last.
  When a later move took the one bore of a hole at one point elsewhere, it is put back with the
  end it was drilled from at that point (`Objective Holder` of `Optical Path.f3z`). Refused
  (`thread-modelled`): `no wall of the hole`, `no wall of the hole at its place`, `face stored in
  several ways`, `face without ends`.
  The section reaches a twentieth of the pitch out of the material. Numbers, no designation
  (loss `thread-groove`). The screws of `Prusawire.2026.R1_Modeled_Belts.f3z` hold alone, but
  the file's design is over SolidCraft's 256 MB limit and stays its solids. Not SolidCraft's
  own modelled thread (`thread` with `modeled`): its groove is 0.7 to 1.6 % of the pitch
  narrower at the pitch diameter than the file's.
- **Thread**, cosmetic (FORMAT.md "Thread") → for each of its faces SolidCraft's cosmetic
  thread (`thread`: `face` a point on the cylinder, `designation`, `series`, `class`; no
  extent: the whole face), under the thread's name (made unique). Fusion sets the face to
  the thread's size and SolidCraft's cosmetic thread leaves it: where the file keeps the
  face with another radius too, an `offset_face` named `NAME (size)` stands in front of the
  thread, on the face as it was, by the difference of the radii (a bore's outward normal
  points to its axis). The point is on the axis' side away from a seam, half way along what
  the copies of the face share. Both name the body of the thread's selection (`body`; the
  thread `target_bodies`), where its maker is told: a point alone is looked for among the
  bodies of every component, the first built taken. A later MoveFace without a turn,
  DeleteFace, Shell or Draft that picks the face keeps it as it was before the thread: its
  point is moved to the new radius (`Resized`; MoveFace2 of `2Z Tram Plate`,
  `PrintNC V4 Metalcutter V4.0.39-B1.f3d`). The designation as the file has it, a numbered Unified size
  with `#` in front (`#10-32 UNF`); the series `unc`, `unf`, `unef` by its text,
  `iso_metric_coarse` for a metric size with its coarse pitch (ISO 261) and
  `iso_metric_fine` for any other pitch. The faces are read when every one is a cylinder
  whose copies (the stored faces with its recipe's tags; one another feature trimmed, or
  whose edges are not read, is set aside beside a whole one, but its circles bound where the
  point may lie: `XRoller Bottom` of the same file, a hole through a hollow profile) are whole bands on one axis,
  circles at both ends and at most a seam, of the thread's radius (half the minor diameter
  in a bore, half the major on a shaft, within 0.001 mm) or of one other radius. The thread
  itself is written only when it also runs over the whole length, its list of 16-byte
  entries is empty and its designation is `M<d>x<p>` or `<size>-<turns> UNC|UNF|UNEF`;
  otherwise it is left out (loss `threads-left-out`, with the first and why) and refuses
  nothing, but the size of its faces is written: Fusion sets the whole face also for a
  thread over a part of it. Where the tags cover
  faces in several places, or none, the copy the thread's selection keeps tells which: the
  stored faces with that copy's tags, on its axis and beside it. Where the faces are not read
  the check decides. A pattern or a Mirror repeats the size, and the thread, with the feature
  that made the face (`Repeated.sized`), as Fusion's copies have it; it may name the thread
  itself (a modelled one is refused: `modelled Thread`). A rectangular pattern whose copies do
  not all stand in the stored body with the thread's size (a hole that leaves the body)
  repeats that size in a pattern of its own, `NAME (size)`, which leaves those out
  (`split_sizes`, against the faces of every stored state); a size no copy of
  which is stored stays with the others. Circular patterns and Mirrors do not do so yet.
  Each thread written is the loss
  `thread-fixed`: the hand is not read (right-handed), and the offset is a number.
- The features stand in place of the component's import features, in that component,
  under the names Fusion shows (made unique in the component). Its occurrences stay where
  they are placed. The histories are written in front of the import features of the other
  components: SolidCraft finds the edge a point names among the bodies of every component,
  each in its own space, so a solid imported before a fillet can take its pick.
- A parameter name that a component written before already has gets `_2`, `_3`, ...
  (SolidCraft's parameters are the design's; loss `parameter-renamed`).

**When the history is the component** (`selfcheck::history`; for each component with solid
bodies the first that fails is its reason in the report):

1. The history of its design was read (the reader's code above).
2. Every stored solid body of the component was carried over and measured by SolidCraft,
   and there is one (`solids-left-out`, `solids-not-checked`, `no-solid`): without them
   there is nothing to check against.
3. SolidCraft opens the history alone, as a design of that one component at the origin
   (`history-not-checked`: not asked or no answer), and builds every feature without an
   error or warning (`history-rebuild`; also when the command line's SolidCraft does not open
   the design and names a feature of it). The warning of a base feature's import feature
   is its solid's, not the history's, while everything it says leaves the solid as it was
   written (`selfcheck::said`, `solid_stands`; the comparison of 5 decides):
   - "N seam edges added to faces that wind around their surface" (every closed net), "N
     edges split where they pass through a face's pole", "N spline patches continued past their
     knot range to their faces' trims" (the same surface, a longer piece), "K edges lie off their
     faces' surfaces ...", with or without its "; N of them by X mm or more, too far for a part
     accurate to ..." (in SolidCraft 0.72.1, `selfcheck::too_far`: advice, nothing done to the
     solid), "the file states a tolerance of ... read at ..." (a finer one);
   - "healed SMLib's check failures: ..." when it ends with 0 failing tests and each step is
     one of: tolerances tightened, curve pieces of no length cut out (both only with "nothing
     moved more than X mm; no tolerance raised", X at most the 0.001 mm of 5), faces split at
     their seam, "N seams moved" (a round face's seam turned clear of its other edges);
   - "N faces between two edges that lie within X mm of each other left out, the two edges made
     one ...", X at most 0.00001 mm (`selfcheck::no_width`: a face of no area), and "face #n not
     imported: / N faces not imported: its coincident boundary edges were collapsed within
     tolerance" (`collapsed`) while the first remark of the same `solid #` counts at least as many
     (loss `faces-of-no-width`; 4 VEX files, `20 - 1x1 Angle (Thick 5-Wide)`, `24 - 3x C-Chan`).

   A warning shows three remarks and "(+N more)". The rest is read from `defects` of
   `document.inspect` (`selfcheck::all_words`, both routes); when the remarks of one body there
   do not begin with the warning's words and count as many, the warning is not known whole and
   refuses. Any other heal (sliver faces removed, edges trimmed, folds taken out), other faces left
   out or turned over, any other "not imported", "imported as surfaces", "pcurves failed" and
   words not known stay `history-rebuild`.

   "needs repair before it can be modelled: SMLib's check fails it: N failed tests: ..."
   (`selfcheck::needs_repair`: the last remark, every test named, before it only the words
   above; the heal may leave tests failing or trim edges with no gap over 0.001 mm) speaks of
   SolidCraft's check of the solid, not of its measures. Such a base feature stands when 5 holds and
   the exact solid would be no sounder (`no_sounder`): each body of the opened history that
   needs repair (`kind` `needs_repair` in `defects`) equals a stored solid of the component of which
   SolidCraft says it too, opened without the history (`stored_document`). SolidCraft repeats the
   remark on an imported solid word for word on each piece a later feature makes of it (a Split
   of `20 - 1x1 Angle (Thick 5-Wide)`: also on a box of six planes), so one piece that passes
   stands for the others with the same words, which 5 compares as every body. SolidCraft checks a solid it
   reads for the first time beside what is asked next, so the plugin asks again until it says so
   (`needing_in_time`, at most 200000 times). A solid a later
   feature used up leaves no such body. Otherwise `history-rebuild`. The loss `base-needs-repair`
   names the feature and the first failing test. Kept so on both routes: `CR1220-2`, `cover-preheat
   v2`, `Voron2_Frame_2020_core` (the exact solid needs it too), `Simplified Holder v4` of
   `Proxxon Holder v1.f3z` (a Combine used the solid up). A later feature SolidCraft refuses for
   it ("fails it as it was before this feature") is an error as any other.
4. Each parameter has the file's value in SolidCraft (`history-parameter`).
5. The bodies are the stored ones: as many, and each stored body equal to one built body in
   volume and area (1e-5 relative), bounding box and centre of mass (0.001 mm)
   (`history-differs`, with what differs). A stored body left without one, whose solid holds
   approximated faces (`tolerance_mm` > 0), may be equal to a built body within that solid's
   own tolerance, by the rule all systems share (`autodesk_core::measure::verdict`,
   docs/inventor/MAPPING.md "Approximated faces"): the history builds the true faces, the
   file stores an approximation of them. Such a component holds its checked history and is
   named apart from an exact one: `within_tolerance` (how many stored bodies) and
   `tolerance_mm` in the report, the item `history-within-tolerance`, the command line's line
   "within tolerance, not exact", a list of its own in the check's report. The fixed limits
   alone hold for a solid without approximated faces, also when SolidCraft says that its
   edges lie off their faces (Inventor's rule widens the area by that gap, this one does not
   yet), and for a solid of several pieces, whose one tolerance says nothing of one piece.
   Kept by it: `Wire` of `3-9 Sample File.f3d`, `Robot Assembly v7` of `Robot Assembly.f3z`
   (one of its two bodies), `BellyJoint` of `TinyEngineer.f3d`. Not: `IntroCube v2` (10.2 mm³
   too little where the approximated faces allow 7.7), `Design 21 v0` (2.3 of 0.19).

Then the design as it is handed over, the histories that passed with the exact solids of
the other components, is opened once: every feature of the histories builds (what SolidCraft says of an import
feature is not theirs), each built body stands at each
placement of its component, and each solid of the other components is there as SolidCraft
measured it alone, at each placement of its component (volume and area 1e-5 relative, the
centre of mass moved by the placement within 0.001 mm), with no body more (unless a solid
was not measured alone). A feature that does not build there although it built alone
costs its own component the history (`history-rebuild`), and the design is opened again
without it. SolidCraft's `evaluate` can say "needs repair" of a base feature in the design and
nothing of it alone (`4089 ADT7410 Sensor.f3d` component `CHIPLED_0603_NOOUTLINE`): the rule of 3
decides then too (`repairs_in_design`). SolidCraft says such a thing of an import whatever stands
beside it, so every component with one gives way in the same opening; of the other features
only the first counts, since one behind it may fail for it. When SolidCraft only warned of
imports, the bodies of the other components are compared in that opening too, and those not
where they belong are written in front (next paragraph) in the next one. When SolidCraft does not open the design at all and its
answer begins with a feature's name, the last component with a feature of that name is
written in front, once, when it holds a feature that names an edge, a face or a body (`6a -
Gantry Left` of `PrintNC-V3.0.f3d`, whose Shell1 finds no face behind the history of `WasteBoard`); the plugin's design opens
there with the failure on the feature, and the component of the first such feature, no import, is written in front in
the same way; else, or when the
answer stays, it gives way in the same manner (the thread of the M5 nut of `New assembly.f3z`, whose face is not
found there though the nut opens alone).

When built bodies are missing where their components are placed and one of those components
holds a feature that names an edge, a face or a body (rule 1 below), these components are
first written before the others, the last of them foremost, and the design is opened again:
what such a feature finds or repeats depends on the bodies built before it, those of other
components too. Each component is moved once; the timelines of two components do not depend
on each other, and the report keeps the file's order. `FlangeCutter.f3z` keeps 12 components'
histories by it and `New assembly.f3z` 3 (its nut, leadscrew and rod). It cannot help two
components that each disturb the other: in `Storage Bin.f3d` a mirror of holes loses copies in
whichever of `Front` and `Back` is built second, and `Back` keeps its solid.

When only solids of other components are not as measured alone, and no body is more or
fewer, the solids of just those components are measured once more
(`selfcheck::others_stand`): the document of exact solids with their import features alone,
the same STEP texts and placements, no history in it. SolidCraft heals an imported solid
beside what is asked, so step 3 can have measured it as written and the design hold it
healed (`docs/WORKING-NOTES.md` "One import can hold a solid as written and healed"). A
body of the design then stands when its volume and centre of mass are those of step 3 and
volume, area and centre of mass are those of the second measure, by the limits above. A
solid a history changed fails that, since no history is in the second opening. Each
component is measured again at most once in an import; the report names them
(`solids_measured_again`). Built bodies have no second measure. The case not covered is a second measure that is again not what the
design holds: the histories are then lost as below.

When the bodies are still not as said (`history-differs` with what `placed bodies` or `bodies of
other components`), the components that are the cause keep their solids and the design is
opened again without their histories, so that one history costs no other component its own
(`selfcheck::unplaced`, `names_geometry`). The first of these that applies:

1. Built bodies are missing where their components are placed, and some of those components
   hold a feature that names an edge, a face or a body (any but a sketch, a revolve, a box
   or cylinder, a base feature's body and an extrude that starts in no face and has no face
   as profile): these keep their solids. An edge or a face is a point, which SolidCraft
   finds among the bodies of every component,
   each in its own space, and says nothing when it takes another component's edge
   (`EnderWire-Open-Initial.f3z`: the chamfer of `5x30 Pin v0`, a cylinder of radius 2.5 at
   the origin, took the edge of the hole of radius 2.5 at the origin of `Thermal Pad`,
   built before it; the pin 588.44 → 588.74 mm³, the pad 23.84 → 23.59 mm³, and the one
   check cost 49 components their histories). The body it changed is as built again once
   that history is gone, and its component keeps its own.
2. The last component whose history holds a thread, a face offset, a Shell, a DeleteFace or
   a Draft (`New assembly.f3z`, where the point on the `420mm t8 leadscrew` is on the `500mm
   smooth rod` too).
3. The components whose built bodies are missing, whatever their features.

Every component keeps its solids when none applies, or when it would take the history of
every component: a body more than the histories give, a solid of another component that is
not as measured alone. Without an answer `history-not-checked`.

When the solids of the other components are more than one design of the check holds
(`Batch::DESIGN`), the histories are opened without them first: components and occurrences
are all there, and the built bodies must be there and no other. What that opening finds
costs a history as above, and it is repeated, still without those solids, until the
histories stand among themselves: the solids come behind the histories in the timeline and
take no pick, so which history gives way is decided among the histories. Once a component
gave way for its bodies after it was written in front, the next opening is the design whole:
no feature was refused, and the rest most likely stand.

- Histories of only sketches, revolves, bodies of base features and extrudes that start in
  no face and have no face as profile: that opening is the last
  (`selfcheck::alone_in_place`). Nothing is lost by it: no such feature names a face, an
  edge or a body, and each solid was measured in step 3 of the loop.
- With any other feature the design is then opened whole, as it is handed over, and judged
  as above; what it still finds is settled by whole openings. Nothing is handed over on
  the word of an opening without the solids.

SolidCraft's memory and time are why (`docs/WORKING-NOTES.md` "Limits and `evaluate`"): an
opening of `EnderWire-Open-Initial.f3z` whole (745 solids, 113 MB) takes 32 to 79 s on
eight cores and 4.6 to 5.7 GB, and eight histories give way there. A
design with fewer solids of other components is opened whole each time.

The report (`history` in `NAME.report.json` and in the plugin's `details`): `outcome`
(`history`: every component with solid bodies and a history to import holds its own;
`partly`: some do; `solids`: none, with the reason `base-features-only`, `forms-only` or
`no-history` when no component has one),
`checked`, the `reason`, `what` and `message` of the first component that keeps its
solids, `solids_measured_again` (above), the sums of features, sketches, extrudes, fillets, chamfers, holes and parameters, the losses, the bodies
built and stored, `components` (each component with solid bodies: its name, outcome,
reason and counts, and `left_out`: the entries without geometry that were not built, by
kind; `base` for one of base features only or of Forms only, `no-history` with its `design` for one of a
design that stores none), `components_history`,
`components_base`, `components_no_history`, `components_solids` and
`timelines_without_solid` (components without a solid body whose design holds features:
nothing of them is written). The plugin's report names the components that keep their
solids, by reason (`exact-solids`). The command line writes `NAME.history.json` beside
`NAME.document.json` (always the exact solids, which the check's second stage opens) and
builds `NAME.sc` from the history when any component holds one. `tools/check_fusion.py`
counts the files that come in as checked history, those with the history of some
components and the components themselves, the components of base features only and those of designs that store no history each apart, and lists the reasons of the others ("What
blocks the most designs (history)"); it changes no verdict.

That table counts files by a component's first refusal, and most refused components hold
several things that are not read. **What to read next is measured by
`python3 tools/fusion_blockers.py`** (reading only, no SolidCraft, the corpus in two
minutes; run it capped like every run): `autodesk2sc FILE --history-blockers`
(`history::blockers`) gives every reason of each refused component (each unread kind
alone, each check of its sketches' curves, the first reason of each feature; a reason that
only follows from another, as a body made by a feature that is not read, is marked and not
counted), and the tool counts for each reason the components where it is the only one, the
pairs and triples that are all that blocks a component, and a greedy order of reading. Its
counts are upper bounds: SolidCraft's check may still refuse a component the reading frees.

**Bodies of a join or cut** (FORMAT.md "The bodies an extrude or a revolve acts on"). An
intersect names its bodies as a cut does.
Rule 1 is in force (`history::used_up`, `taken_in`; read by `structure.rs`, so it holds for
the exact solids and for the solids a history is compared with). Rule 2 is in force for the
one case named in it; the rest of it and rule 3 are proposed: counted on the bytes, not
tried in SolidCraft.

1. **A body a join took in whole is not in the design**, counted as `info`
   (`body-used-up`), as a Combine's tool is: a body whose record stands in list 2 of a
   joining extrude, revolve, Box or Cylinder of the feature list and says it is gone. Only where the bytes
   leave no doubt that one remaining body holds it, else it stays:
   - list 3 names exactly one body beside those of list 2; that body is not gone, or a
     later join took it in whole under this same rule; the bodies and the join are of one
     component;
   - every later feature of the component is a sketch, an entry that makes no geometry, a
     RemoveBody of another body, an
     extrude, a revolve, a Box or a Cylinder that joins or makes a new body, or one that cuts and names other
     bodies only; a fillet or a chamfer names edges and not its body, so any one counts as
     a change;
   - no later feature of another component names that body, but to join to it.

   Without the last two conditions solids go that do not lie in a remaining body any more
   (FORMAT.md has the counts). Lists that are not read use nothing up.
2. **A join or cut names its bodies**: `participants` the names of the bodies list 3 names,
   only where the component has other bodies at that step, a body of a base feature or of another
   design among them (`history::finds_bodies`); their makers get `body_names` as for a Combine,
   also when an OffsetFaces is the one feature that names a body (`Button` of `Four Button Module.f3d`). A join of named bodies keeps the first one's name (a command's
   `targets` and a document's `participants`, docs/WORKING-NOTES.md "Bodies by name"), so
   the survivor, the one not in list 2, is written first.
   **In force** (`history::Known::acted`) for every joining, cutting or intersecting extrude, revolve,
   Box and Cylinder whose lists leave no doubt: every selection one record, each a body that
   can have its name here (its maker's, a Split's, a Mirror's or a pattern's), of a join one
   survivor, or several when it takes none in: each region joins the named body it touches,
   the named bodies stay apart, and one that is not named is left as it is though a region
   touches it. Otherwise it is written without names, on every body it meets, and SolidCraft's
   check decides. A join that makes a body besides its participants (list 1, FORMAT.md) is
   written as a join: SolidCraft gives the loose piece to the named body with a warning, and
   where a later join connects the piece the body is the same (loss `joined-later`; `ActionEmblem`
   of `TinyEngineerBellButton.f3d`, `case bottom v6`). Where a later feature names the piece it
   would need the profile's regions parted into a join and a new body, a feature the designer
   never made: `Crankcase body` and `Piston` of `3D Printable Radial Engine` stay exact solids. Neither
   `targets`, `body_name` nor `body_names` makes the piece a body. The same for a joining Combine whose
   tools lie apart (SolidCraft: "Combine Join keeps the 2 separate pieces of `A` in one body"): 16
   components of `Dropbear (with materials).f3z`.
   A joining extrude that made its bodies and whose selections name no body record
   (`history::joins_nothing`) is a `new_body`: a join would meet every body it touches, or have
   none. Loss `join-new-body`, degraded; confirmed: `planet 4 v2` of `MGB_3.f3z`. A cut that names
   none and has only sketches in front of it (`history::cuts_nothing`) is left out: loss
   `cut-of-nothing`, dropped.
   A Split needs names nearly always, for both pieces are there from then on: the
   next cut of `1 - 1x1 Angle (Regular 2-Wide).f3d` would take the piece its user kept.
   The several bodies of one feature are named (`history::Taken`, `made_one`, `name_made`) for a joining extrude of a
   profile of one sketch whose bodies, the survivor and those of list 2, are all the bodies one
   extrude, revolve, Box or Cylinder made, and no other, except every body of other features no join in
   front went into (`Taken::others`; `3D Label.f3d` Extrude3: the plate of Extrude1 and six letters into
   the seventh). That join has its `participants` always
   (without them it takes in every other body it touches: `hitbox box v18` of `hitbox_shell.f3z`,
   Extrude2). When a later Combine, Move, Mirror,
   pattern, RemoveBody or Shell names the survivor, that body is no longer one of the feature's several, and
   what would be refused as naming one of several is written. Which record is which lump
   does not matter there: the joined body is the same whichever lump had
   the survivor's name, and `participants` gives it that name (tried both ways on
   `issue-18-plant-platform/Plant Platform.f3d`: the pattern and the Combine behind build
   the same body). Refused as before: a feature between the two that names one of the
   bodies; one that names a body the join took in; a join of some of a feature's bodies
   only (its `participants` would name bodies that are not told apart); the copies of a
   pattern; a join whose profile is of several sketches (it is written as several joins, and
   which of them takes a body in is not known); all of this only where the bodies are not told
   apart (below). The join must be read without doubt: one survivor, every selection one
   record, every body of list 2 named by list 3 and gone.
3. A body of list 2 is used up for every later feature that names one.

Written without names, where rule 2 would ask for them: a body an earlier cut parted, the
cut naming that body and having made the other piece, where the pieces are not told ("The pieces of a
cut"; `Known::parted`: in `1st stage planet carrier` of `Iteration 1.f3z`
SolidCraft leaves the hub the name, and the next cut, limited to that name, missed the ring;
not when joins took every piece the cut made back into that body: it is
one again and has its name); a feature with no holder; a
selection that names no record or several; a body no earlier feature of the component made; a
body used up before; a body of list 2 that list 3 does not name; a join that leaves two or
more of its bodies and takes others in; one of the several bodies of one feature that are not told apart (below),
unless the feature takes them all.

**The pieces of a cut** (`history::Parted`, `import::pieces_as_parted`, `selfcheck::pieces_told`;
FORMAT.md "The pieces of a cut"). For a cut or intersect by an extrude, a revolve or a Combine (not
into a new component) that made bodies of those it changed, where any selection of a body names one it
made. Every piece has its record's name: the body changed `Body N`, those made in the feature's
`body_names`. Which piece SolidCraft gives which name is its own order, so it is told by the solids:

1. The import reads each piece as it was at the end of the step that made the new ones, from the history
   behind the model of the blob that lists them all.
2. The design is built up to the cut, and those pieces are opened beside it. A piece is the same as
   one of the file's when volume and area agree within 1e-3 and the box within 0.01 mm, with that one only.
3. Where SolidCraft gave a name to another piece, the names change places in the cut and all in front
   of it; the features behind keep theirs. Cuts are taken in their order.

No feature is added, and the finished history is compared with the stored solids as strictly as any.
Refused, `cut-pieces`: `piece not read`, `cut not built`, `not told apart` (other pieces than the
file's, or two alike), `not asked` (nobody to build it). Up to the cut a refused fillet is not asked
for in its other forms, so it ends there as `cut not built` (`inputBase` of `MOD_JOINT.f3z`). Built to
exactly the stored solids: `Design 7 v2.f3d` (whole), a component of `Carrot_Patch_V1.1 2.5kg version.f3d` and
the main one of `macro keyboard v2.f3z`. Read and held by a refusal of SolidCraft's: `Spoon.f3d`, `Jig`,
`Case_Revision 1` v14 and v15 (`REFUSALS.md` "Behind a named piece of a cut").

What it costs is the component's whole decision, not the telling: 0.1 s for `Desk` of `TinyEngineer.f3d` and 11 s
for `mcu_base_einsy v2` (117 features up to the cut), but a component refused unasked before is now asked for in
every way. `Desk` ends at Fillet7 or Fillet2 in each of them, 51 openings of about 10 s; the file takes 924 s with it and
419 s without. No two of the 51 are the same design up to and with the refused feature, but the last full
one, which gathers the report's refusals: there is no answer to take again. 338 of the 495 s go to the ways behind the
first, which differ from it in front of the refused fillet. To leave them out would be a guess about a body
built otherwise.

**Several bodies of one extrude** (`history::told_apart`, `entries_of`; FORMAT.md "Which record is
which lump"): an extrude that makes new bodies, with a profile of one sketch and one pieces object that
has as many entries as the extrude has bodies, has its bodies told apart. Its `body_names` then
stand in the order in which SolidCraft gives them out: a body's place is that of the first point
of `profiles` that lies in it (docs/WORKING-NOTES.md "Bodies by name"). Any later feature can name
one of them: a Combine, Move, Mirror, pattern, Split, RemoveBody, Shell, a join or cut by its
`participants`. Every other extrude with several bodies, and every revolve, is as before: a
feature that names one of them and not all is refused.
Of the 24 files that named the reason one keeps it (`tangletron-3000.f3z` `Rotating Platform`: 3
entries, 2 bodies). SolidCraft builds `BooleanIntersectDouble.f3d`, `Strap` of `Shifter Cover.f3d`,
`Ground Platform` of `tangletron-3000.f3z`, `Smooth Rod R` of `RCM_f360_archive.f3z` and `Stepper
Crossbar` of `Case_Revision 1` to exactly the stored solids. Not built: `Shifter Cover v2` (SolidCraft's Draft refuses), `single claw
v1` of `entire assembly v5.f3z` (a fillet larger than its faces) and the gear box of `Iteration
1.f3z` (docs/WORKING-NOTES.md "An extrude of a face").

Rule 1 leaves out 37 listed bodies in 24 files, 32 of them solids in 19 files; each of the
32 lies wholly in one remaining body of its component (measured in SolidCraft), and no
component loses its last solid. Without its narrowing it would take 452 solids of 84 files
and leave 11 components with none.

What rule 1 keeps though it may be surplus (`history::joined`, `Structure::joined`: 418 bodies
in 76 files) is told, or proved surplus:

- **The history proves it** (`selfcheck::decide`): when the built history does not equal all
  stored solids of the component, it is compared with those without the bodies a join took in,
  all of them at once. Equal in every measure: the component
  holds its history, and these bodies are in no design written, counted as `body-used-up` and
  in `history.used_up` (`import::settle`, the same for both routes). A component refused
  later, in the whole design, keeps them. **Where no solid is left** the comparison says nothing: the
  history is held only when a component whose history has features of this one (its body was moved
  there: `History::lenders`) holds that history, equal to its stored solids (`refuse_unproved`);
  otherwise `history-differs`. The root of the three `3D Label` files: seven bodies joined, the one
  that is left moved out, the file still stores them.
- **Otherwise it stays and is named** (`body-joined-kept`). The choice between history and
  solids does not change by it. A history given only by the option `content` = `history` does
  not hold it as a solid, so there it is not named.

The check counts both apart ("Bodies a join took in" in `check-fusion.md`), in no verdict: the
command line's design holds the named bodies too. Each route decides a history alone, so one
may prove a body surplus that the other keeps and names (`EnderWire-Open-Initial.f3z`,
`Test Plate`): no difference between them, counted in `bodies.joined_one_route`
(`plugin_judged`; told by name and component, not measured against each other). Rule 2 concerns 5 components whose history is
read and refused by the check.

Code of rules 2 and 3: `extrude_header` and `revolve_header` (read the lists), the component
reader's `gone` and the writer of extrudes and revolves.

**Not written yet** (FORMAT.md "The history" holds the bytes or the open question): an
extrude from an object whose face is not had as one plane
parallel to the sketch ("The face an extrude starts from or goes to"), the tapers SolidCraft does
not build ("What is written", "Taper angles"), a revolve
to an object or with a setting not proved, a profile of faces with a sketch text or single sketch curves, of faces in several planes or of a
face the design keeps no copy of alone or more copies of than faces picked (`profile-faces`), sketch constraints and
dimensions, splines, ellipses and points of class version 10, the forms of "More forms of fillets and chamfers" below, a Move of faces, sketch objects or components, of a body another kind made or
without a stored motion, a Split by a body that is no flat sheet, a curved face, curves that do not join or curves and planes together, a Mirror of patterns or of a feature kind not named above, a rectangular
pattern of an imported body's faces or with directions that are not proved, a
circular pattern of three instances or more over a part of a turn or of a feature kind not named above,
every other feature kind, and
a design whose own structure holds several components (the features of an assembly made in
one design).

The rules that hold for every system (the reference is the solid stored in the file, nothing is
dropped silently, the design SolidCraft gets) are in `CLAUDE.md` and
[the Inventor mapping](../inventor/MAPPING.md); what Fusion shares with them moves to a shared
doc when its first rule is written.

#### A fillet or chamfer asked for another way

SolidCraft can refuse a fillet or chamfer as it is usually written (every edge in one feature, with
their tangent chains) and build the same one asked for otherwise. When the first refusal of a
history is a blend's, `selfcheck::asked_another_way` asks, up to that feature, first for a fillet of
several edge sets as one feature (below), then for each edge as a feature
of its own (`Fillet3`, `Fillet3 edge 2`, ... in the file's order), then for the picked edges without
their chains; where the file marks the chain as off, without the chain first. Each edge as a
feature is asked for of at most 8 edges (`EACH_EDGES`; it frees `Non_movable_piece.f3d`, 2 edges): without
that limit PrintNC V4 Metalcutter B1 took much longer and gained nothing. Both
at once gave no component of the samples its history and is not asked for. Last, for
a later set of a fillet, all its sets up to this one without their chains
(`History::sets_asked_again`): the chain of the first can take the edges of the second (Fillet5 of
`ButtonPocket` in `TinyEngineerBellButton.f3d`). When
all of these are refused, the picked edges alone without those SolidCraft refuses alone too
(`History::with_edges`, of at most 8 edges; loss `picked-edges-left-sharp`, degraded, with their
count): Fusion leaves a picked edge sharp that it cannot blend and rounds the others (FORMAT.md
"Fillet"). `door_hinge_x4.f3d`, Fillet3. The
first way that builds is kept, and the next refused blend has its turn. When one is refused in every
way, or something else is refused, the history stays as it was, refused. The edges and the size are
the file's in every way and the solids are compared all the same. A pattern or mirror that repeats
the blend repeats all its pieces. A history that builds other solids than the stored ones is asked
once more with the chains off that the file marks so (`History::without_chains`).

A history is asked for **step by step** (`Host::stepped`, `selfcheck::steps`): the design is opened with its
marker behind the first feature, which then moves on one feature at a time, and the first refusal ends it.
Opened whole, SolidCraft goes on past a refusal and looks for the largest size that fits each later refused
blend, 5 to 45 s each time (docs/WORKING-NOTES.md "Limits and `evaluate`"). So:
- a way that would be taken when it builds is asked for with the whole history: that every feature up to the
  blend stands without a word says that the way builds, and the walk goes on to the next refusal or the end
  (`goes_on`). The other questions end at the blend;
- a history that stays refused is opened whole once, on the command line, for its message names every
  refusal; not when the first is of the last feature. The command line goes
  on in the design that stopped, kept open meanwhile (`CliHost::open`). The plugin's message names the first alone;
- a history with moved faces is opened whole the first time: the faces missed are looked for together;
- so is one with a feature that makes a body without naming it (`leaves_a_body_unnamed`): SolidCraft builds
  such a design whole as it opens, wherever the marker is, and would build it twice (`Adjust_screw.f3d`);
- a design refused once in an import is not asked again (`Host::refused`).

Most ways differ in the refused blend alone, and SolidCraft builds everything before it again for each
design (`docs/WORKING-NOTES.md` "Nothing is kept from one staged design to the next"). So the blends of
these ways are **tried one behind the other in one design** (`Ways`, `Host::tried`, `selfcheck::tries`): the
features before the blend, then each way's blend, the marker moved over them to the first that
stands. A refused feature leaves the model as it was, so each is built on what its own design would build it on.
- A refusal there is the way's own. One that stands is asked for in its own design, but for a question that
  ends at the blend, which is answered. Nothing else of the design is used.
- The first way is asked for alone, for it is mostly the one that builds; so is the second where it
  stood for the same blend in an earlier history of the component. Behind a way that differs before the blend at
  most four are tried ahead (`TRIED_AHEAD`).

With the chain off SolidCraft builds the picked edges and warns of those they run on into ("N edges
that the picked edges run on into smoothly are still sharp because tangent_chain: false ..."). That
refuses no history (`selfcheck::chain_left_sharp`): Fusion leaves them sharp too, and the bodies are
compared (loss `chain-left-sharp`, degraded).

**The sets as one feature** (`selfcheck::sets_as_one`, `History::sets_as_one`): Fusion blends all sets at
once, and SolidCraft's fillet takes a radius for each edge (`edge_radii`, `docs/WORKING-NOTES.md`
"Fillets"). With it the chain is off, so the edges the chains run on into are named as well:
`model.edges` lists the edges of the body before the fillet (in the refused design, rolled back, while it
is open: `Host::edges_after`), and `chain::beyond` follows each
pick over lines and arcs that meet in one tangent; a picked edge keeps the radius of its own set,
and a set whose chain the file has off is not followed. When that is refused, the picks alone. Three
openings up to the feature at most, two when no chain runs on. The feature has the first set's name and place, the ids
of the others stay free, and a pattern that repeats the sets repeats it once. Loss
`tangent-chain-spelt-out` (degraded): the edges are fixed, a later change of the design adds none.
`Clamp` of `TinyEngineerBellButton.f3d` is built so. A history that builds other solids with its sets one after the other
is not asked for so but for its hollow edges (below): it gave the same solids in both components where it was measured
(`z_chain_guide`, `110mm_Y_alignment_spacer_x2`). A refused fillet is not asked for with its hollow edges
first: that builds three of 101, whose later features stay refused (`REFUSALS.md`), for up to four more openings each.

**A history whose starting solid SolidCraft does not cut or join** ("the first operand already fails
it") is asked once more with its base features' solids written with the uncertainty 3 · d / 100, d the
largest gap of an edge (`History::with_raised_bases`; docs/WORKING-NOTES.md "above 500 times u"): Case
Top of `Dial Caliper Case.f3d`, Split1 of `Top_Assembly_081426a.f3z`. Only then: with it SolidCraft heals some solids it otherwise takes.

**A history that builds other solids** is asked again for its fillets and chamfers, each way for the
whole history, until one equals the stored solids:
1. the hollow edges of one radius first (`selfcheck::hollow_first`; FORMAT.md "Fillet"): the
   sets of a radius as one feature, before it one of their hollow edges between flat faces, with the chains
   spelt out and then the picks alone. SolidCraft's faces and edges of the body before the fillet say
   which are hollow: for several fillets the whole design is built once and rolled back to each (`Host::rolled`),
   since built anew up to each a history of 100 features takes minutes. The feature takes the name of a set that no longer stands alone; a fillet
   of one set is parted into `Fillet1 hollow edges` and `Fillet1`. Loss `hollow-edges-first`
   (degraded). `Hat` of `TinyEngineer.f3d`, both `Arm Steering`;
2. every chain off (`History::picked_alone`; loss `tangent-chain-off`, degraded): the picks hold the
   file's whole chains. `AC_Power EMI Filter v1` of `FlangeCutter.f3z`. Asked too for a history
   that is refused, when SolidCraft warns, up to the refused feature, that a blend without its chain
   leaves edges sharp (`selfcheck::chains_before`): the chain gave that feature another body.
   `door_hinge_x4.f3d`: the chain of Fillet1 runs over 4 edges Fusion left sharp;
3. a picked face's edges as the body has them when it is built (`selfcheck::bordered_as_built`): the
   kept copy can be older than a change of the face. `Chanfrein6` of `Component` in
   `Closed_Exhaust_Plate_MM.f3d`. Only for a set of picked faces alone, all on one flat face.

Loss `blend-by-edge` (degraded), counted by blends; one whose chain is off as in the file no longer counts in
`tangent-chain-default`.

#### More forms of fillets and chamfers (not implemented)

The bytes are in FORMAT.md "Fillet" and "Chamfer". SolidCraft's chamfer has one size for a
feature, so each set stays a feature of its own, as they stand; a fillet's sets do too, in the
order "Fillet" says, until SolidCraft refuses one. The check against the stored solids decides
every one of these, as ever.

Still refused by name: a tangency weight other than 1, variable radius, chord length, a set
or a fillet that names no size (`no radius`, `fillet-header`), a full round of other faces, a
chamfer whose header has 3 and whose edges meet in a corner (`chamfer-header: blended corner`), a pick that keeps
no edge (`edge not stored`).
What SolidCraft 0.72.1 can take of them (own blocks and stadiums; how each is written:
`docs/WORKING-NOTES.md` "Fillets"):

- **A tangency weight: nothing.** No style of its fillet has another section than the circle's
  (or its ellipse), so the conic of FORMAT.md "Fillet" cannot be asked for. The most common of
  these forms: 14 components of 9 files, 10 held back by it alone; the three files that lack only one
  component of these forms (`CUBIC TORCH v11`, `Toy Car with Animatiion`, `wheel_mesh`) all have it.
- **A chord length** is SolidCraft's `chord`, the same measure; both samples have a tangency
  weight beside it, so neither can be built.
- **A variable radius** is `variable`, or `spline` with radii and knots. On a closed loop the
  constant edges come first as a fillet of their own with `tangent_chain: false`, then each
  varying edge alone. The law between two `MidParams` is not known, and the one component it alone
  holds back (`Flip Chip` of `Motorcycle Suspension Linkage.f3d`, three copies of the file) has a
  Split in front of it that SolidCraft does not make.
- **A full round of other faces:** SolidCraft's `full_round` takes three flat faces with parallel
  sides, so not 8870 of `Carriage` (FORMAT.md "Fillet"), the one component it holds back.
- **A chamfer whose first face is not told** (6 components of 6 files) **or lies at a level edge between faces of
  equal z** (2 of 1 file): none is held back by these alone. `Screaming Rubber Chicken Mod` of
  `Prusawire.2026.R1_Modeled_Belts.f3z` has both and nothing else. Read by way of trial (the normal of an elliptical
  cylinder, names matched without a later step's mark, FORMAT.md "Chamfer"; either face at the level
  edge) its history is written whole, and SolidCraft refuses 11 of its fillets, from Fillet1 on, and Chamfer3.
- **A chamfer's header of 3 with a corner:** the choices of `solid.chamfer` are `mitre` and `chamfer`, the
  flat face header 1 stands for (`docs/WORKING-NOTES.md` "Chamfers at a corner"); neither is a blend. `Case` of
  `EnderWire-Open-Initial.f3z` is the one component it holds back; its stored body has a
  surface that is not carried over, so nothing would confirm its history.
