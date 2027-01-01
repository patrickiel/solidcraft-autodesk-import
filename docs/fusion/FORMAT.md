# Fusion format notes

What this project knows about Autodesk Fusion design files (`.f3d`, and `.f3z`, which projects
publish for designs made of several), stated as facts about the bytes found by studying sample
files. `crates/fusion-core` is written from this document and `MAPPING.md`, and from nothing else.

Studied so far: two files in detail, every file of the corpus at the level of the archive and
of the tags of its solid blobs ("The corpus at a glance"), and the design streams of every
design as far as components, occurrences and the ownership of bodies go (section 3).
`crates/fusion-core` reads the archive, the solid blobs and a design's structure
(`fusion_core::structure`: components, occurrences, the bodies each component lists) and
writes a file as a design of its exact solids (`MAPPING.md` "Writing a design").

## Sample files

| File | Written by | Solid blobs |
|---|---|---|
| `Lego.f3d` | ASM 230.4.0.65535 OSX, May 2024 | 1 `.smb`, 1 `.smbh` |
| `quadruped-v1-urdf-source.f3d` | ASM 231.6.3.65535 NT, April 2026 | 15 `.smb`, 14 `.smbh` |

Both are corpus files (`corpus/fusion/README.md`): `Lego.f3d` from `seanvelasco/fusion`,
`quadruped-v1-urdf-source.f3d` from `danielzhang122/quadruped-robot` (folder `cad/`), under
`corpus/fusion/files/github/`.

For the design streams (section 3), the smallest file of each case:

| File | Shows |
|---|---|
| `M3 8mm Socket head.f3d` (`github/VzBoT3D__VzBoT-Vz330`) | one component, one body, no history: 161 objects |
| `Lego.f3d` | two components, one occurrence at the identity, a body with history |
| design 118 of `out/fusion-extracted/9edd175c9209f8c6817a` | three components, five occurrences with transforms (one part four times) |
| `quadruped-v1-urdf-source.f3d` | 15 components, each with its `.smbh` and `.smb`; bodies with names |
| `Engine Assembly .f3z` | a root design whose occurrences are other designs of the archive |
| `Basic_Arduino v1.f3d` | occurrences with a name of their own (`Board:1`) |

## The corpus at a glance

All 723 files of the corpus (611 `.f3d`, 112 `.f3z`) walked on 2026-12-02 with a script like
`tools/fusion_solids.py` (archive members; each `.smb`/`.smbh` by its tags up to the end marker).

- **Not designs:** 32 files are macOS resource forks (`._NAME.f3d`, most under `__MACOSX/`), as
  in the Inventor corpus. One `.f3z` (`OpenEarable ExG Earpiece.f3z`, 67 MB) starts as a ZIP but
  has no end record where one is looked for (cut off, or a ZIP64 archive: not examined).
- **A `.f3z` is a ZIP of designs:** its members are `.f3d` files named by a GUID (2 to 11 in
  most, 1801 in all 111), `.json` files, a `RedirectionsStream.dat`, and no solid blobs of its
  own. A few hold a further `.zip` or an `.f2d`. With them the corpus holds 2491 designs.
- **Archive members** are stored and deflated (1261 designs), stored and Zstandard (1121) or
  all deflated (109).
- **Solid blobs:** 32609, of which 32579 end exactly at their end marker with no tag outside
  Inventor's table (seen: `04 06 07 08 0A 0B 0C 0D 0E 0F 10 11 13 14 15 17`). The other 30
  stop at a tag byte `09`, which Inventor's table does not have ("The tag `09`" in section 2).
- **The width follows the platform that wrote the blob**, not the release: every blob whose
  second text ends in `NT` is narrow (27853), every one ending in `OSX` is wide (4691), and
  35 old ones (version 22100, platform `Unknown`) are wide. Both widths occur in every version
  from 22300 to 23200.
- **Versions** 22100 to 23200. 23200 (7577 narrow, 747 wide blobs) is beyond what Inventor's
  reader was worked out on (`autodesk_core::layouts`, up to 23100).
- **The first text** is `Autodesk Neutron` in every blob; the two tolerances 1e-6 and 1e-10.
- **`.smb` against `.smbh`:** all 20303 `.smb` have 10 as the first f64, no history, and 2, 4
  or 6 as the fourth header number; all 12276 `.smbh` hold a history and have 3, 5 or 7 there.
  The first f64 of a `.smbh` is a multiple of 10 from 0 to 230 (50 most often) and the same in
  every `.smbh` of a design (1820 of 1821 designs): a number of the design, not a unit.
- **Designs and blobs:** 1825 designs hold both kinds, 503 only `.smb`, 162 no blob at all,
  1 only `.smbh`. Blobs also lie in folders other than `FusionAssetName[Active]`:
  `FusionAssetName`, `AggregationAsset`, `MfgWorkingModel`.
- **Design streams:** the folder with `MetaStream.dat` and `BulkStream.dat` is `Design1` in
  most designs, else `FusionDesignSegmentType1`, often with `FusionACTSegmentType1` and
  `FusionBrowserSegmentType1`; `Animation…`, `SimCase…`, `SimStudies…`, `SimModel…` and `CAM…`
  segments, `Toolpath` and `Simulation Model` folders occur in designs that use those workspaces.
- **Record names:** 112. Beyond those of the two files studied: `t_spl_sur` (T-spline, with
  `t_spl_subtrans_object`), `loft_spl_sur`, `cl_loft_spl_sur`, `sweep_sur`, `rot_spl_sur`,
  `sum_spl_sur`, `off_spl_sur`, `ortho_spl_sur`, `defm_spl_sur`, `sss_blend_spl_sur`,
  `srf_srf_v_bl_spl_sur`, `helix_spl_circ`, `helix_spl_line`, `helix_int_cur`, `proj_int_cur`,
  `surf_int_cur`, `spring_int_cur`, `sss_int_cur`, `offset_int_cur`, `off_surf_int_cur`,
  `defm_int_cur`, `degenerate_curve`, `wire`, and attributes (`NMx_…-NamingMatching-attrib`,
  `rgb_color-st-attrib`, `name_attrib-gen-attrib` kinds, `DXID-attrib`). Which of them the
  shared reader carries over is not measured.
- **`sweep_sur`, the fit of its net:** the net behind the recipe (a straight line swept with a twist, the law
  `ROTATE(SIN(...))`) carries its own fit tolerance, 0.0034749743 cm in the tools of Combine1 and Combine2 of
  `Claw_Undermount v8` (`CENTERSTAGE_Off_Season_Fusion360.f3z`), above the 0.01 mm of Inventor's five. The net
  lies up to 0.034 mm off its face's edges, which are the true ones: a face 0.0009 mm wide lies wholly beside its own
  surface. The knots run only from 0 to 1.7476651e-5; rescaling them changes nothing for SolidCraft. What the true
  surface is only the recipe says, and the recipe is not read. Laying a ruled surface between the long edges
  is right for the slivers and wrong for the wide faces (up to 0.92 mm off an edge).

## 1. The container

A `.f3d` is a ZIP archive. Its members are stored, deflated (method 8, `Lego.f3d`) or Zstandard
(method 93, the 2026 file). Members seen:

| Member | Holds |
|---|---|
| `Manifest.dat` | texts with a u32 count (`FusionDocType`, `.f3d`, GUIDs, the asset folders: "The asset folders") |
| `Properties.dat` | a u32 byte count and JSON: `{}`, or `{"OldVersionUris":["urn:adsk.wipprod:fs.file:vf.<id>?version=N", ...]}` in a design of a `.f3z` |
| `ComponentReferenceData.json` | `{}` in every file looked at; absent in `Lego.f3d` |
| `RedirectionsStream.dat` | in a design of a `.f3z`: JSON, `designs` with `targetFileName` (the member), `displayName`, `lineageUrn`, `versionUrn`, `file-version` for the designs of the archive (section 3, "Other designs") |
| `FusionAssetName[Active]/Manifest.dat` | the asset's name, GUIDs and type ("The asset folders") |
| `FusionAssetName[Active]/Breps.BlobParts/BREP.<guid>.smb`, `.smbh` | the solids (section 2) |
| `FusionAssetName[Active]/Design1/MetaStream.dat`, `BulkStream.dat` | the design (section 3); the folder is `FusionDesignSegmentType1` in the 2026 file, which also has `FusionBrowserSegmentType1` and `FusionACTSegmentType1` with the same two streams |
| `FusionAssetName[Active]/ProteinAssets.BlobParts/ProteinAsset.<guid>.protein` | not studied (the bulk stream names it beside a material name) |
| `FusionAssetName[Active]/DesignConfigurationTable.BlobParts/*.dsgcfg`, `*.dsgcfgrule` | 2 bytes each |
| `FusionAssetName[Active]/Previews/small.png` | a preview picture |

### The asset folders

A design's archive holds one folder for each asset of the document: the design itself and
what the other workspaces made of it (toolpaths, animations, simulation models and studies,
flat patterns). Counted on 2026-12-18 over the 1617 designs of the files up to 100 MB (the
`.f3d` files and the designs unpacked from every `.f3z`).

**Proved.**

- **The design's folder is the one named `FusionAssetName`** (`FusionAssetName_2` in a
  few). Every design has exactly one (1613 of 1613 looked at); it holds the design segment (`Design1` or
  `FusionDesignSegmentType1`, section 3) and the blobs of the design's bodies.
- **`[Active]` marks the asset that was open when the design was saved**, not the design:
  exactly one folder of a design has it (1613 of 1613 looked at). It is the design's folder
  in 1577 designs, and in 36 another asset's, the design's folder then being plain
  `FusionAssetName`: `Toolpath[Active]` (30: saved in the Manufacture workspace),
  `Animation[Active]` (4), `Simulation Case[Active]`, `Simulation Case_2_2[Active]` (1 each).
- **In those 36 the design is in `FusionAssetName/Design1` as in any other design**: the
  same classes, the same layouts, stream versions 4 and 5. The reader of the structure and
  of the history reads it with no change but the folder: the three smallest
  (`Caliper Bracket - CAM Setup.f3d`, `Part Off with Fillet.f3d`, `Toolpath Selection.f3d`:
  one component each, a `.smbh` with one body) give a history with no refusal that
  SolidCraft builds to exactly the stored solid. Of the 35 files of the corpus that hold
  such a design 23 hold a history: 13 of their 84 components come in with it, checked, 7
  files whole; the others are refused for the reasons any design is (`DeleteFace`,
  a revolve about a face's axis, bodies of a `ComponentFromBodies`, a
  history that builds other solids). All 319 blobs of the 35 lie in
  `FusionAssetName/Breps.BlobParts`, and with the structure read only the bodies the
  components list are the design's (576 placed bodies where every body of every blob
  with a history gave 215: `Caliper - Back - Setup.f3d` 84 before, 40 listed).
- **The other assets' folders hold a `Design1` of their own that is not the design.** In
  35 of the 36: `Toolpath` (31 segments), `Simulation Model` (31), `Animation` (9),
  `Simulation Case` and `Simulation Studies` (1 each) have no component object
  (`E03784ED`), no timeline (`B65B5682`), no feature list (`2F4C1849`) and no blob in their
  folder; their class tables name the modules `CAM`, `SimIdealizations` and the like
  beside `Body`, `Component`, `Geometry`. So a segment is the design's by its asset
  folder's name, never by the mark and never by being a `Design1`.
- **Each asset folder has a `Manifest.dat`**: s16 the folder's name without the mark
  (1949 of 1949 folders), s16 a GUID (the asset's), s16 a GUID, s8 the asset's type, then
  module names with versions (`Application`, `ParaMesh`, `Server`, `MSFWorkingModel`), s8
  `Neutron3DAssetType`, the GUID pairs of the assets it is made from (the simulation
  model's names the toolpath's and the design's) and s8 `Design` twice. Types seen:
  `FusionAssetType` (1681 folders), `CAMAssetType` (83, all `Toolpath`),
  `SimModelAssetType` (83, all `Simulation Model`), `AnimationAssetType` (67),
  `SimCaseAssetType` (18), `SimStudiesAssetType` (17).
- **The type does not single out the design**: `FusionAssetType` is also that of 68
  folders derived from the design, each with a design segment of its own
  (`FlatPatternAssetSubType...` 36, `SimulationModelAssetSubtype` 15, `AggregationAsset`
  5, `MfgWorkingModel` 5, `SimGenerativeModelSubtype` 5, `MachineAsset` 2); 38 designs
  have two to nine folders of that type. One `SimulationModelAssetSubtype` segment of the
  35 holds a timeline and a feature list: a copy of the design for the simulation.
- **The archive's own `Manifest.dat`** ends with: `00`, s16 the GUID of the marked asset
  (the first GUID of that folder's manifest, 1613 of 1613), u32 count and s16 names, u32
  count and s16 names, then `01`, or `00` or `01` and one or two s16 texts (a name, a
  lineage URN). The two lists together are the archive's asset folders (1613 of 1613). The
  first name of the first list is the design's folder (1613 of 1613); the second list
  holds `Simulation Model` and nothing else (83 designs). Before them: s8 `3-2-0-0`, s8
  `FusionDocType`, s16 `.f3d`, `Fusion Document`, `A Fusion Document`, two GUIDs, 4 bytes
  that end `00 08`, u32, u32 count and (s8 module, u32 version) pairs (`Application`,
  `CAM`, `ParaMesh`, `SimCommon`, ...).

**Inferred.** The marked asset is the workspace that was in front at the save: the names
say so (`Toolpath` is the Manufacture workspace's asset and those files are the course
files of CAM lessons); no file saved on purpose in two workspaces was at hand.

**Ruled out.** The design's timeline in another folder, under another stream name, in a
nested archive or in a layout of another release: it is where it always is. The mark as
the sign of the design's folder (the rule until 2026-12-18, which left these 36 designs
without structure and history; their bodies came in all the same because the blobs were
then taken from every folder, `bodies-not-chosen`). The asset type as that sign.

**Open.** The four designs whose archive manifest the count's search from its end did
not find (`Black Tote.f3z`, `Wheel truing stand (copy).f3z`,
`wheel_aligment_arm_right_20mm_offset.f3d`, `uniDelta.f3z`: their folders are as above);
what tells the two lists of the archive's manifest apart; the second GUID of an asset;
the files above 100 MB (11, not looked at); the segments of the derived assets, whose
blobs `design_blobs` leaves out as not the design's folder's.

## 2. The solids

Each `.smb` and `.smbh` member is the tagged stream Inventor keeps in `PmBRepSegment`
(`docs/inventor/FORMAT.md` section 6, "The tagged stream"), read by the same code
(`autodesk_core::brep`). What differs:

- No bytes in front: the member starts with the text.
- **Two widths.** A blob written on macOS (`Lego.f3d`) starts with `ASM BinaryFile8`: the four
  numbers after the text and the tags `04` (integer), `0C` (reference) and `15` (enumeration)
  carry 8 bytes. A blob written on Windows (the 2026 file) starts with `ASM BinaryFile4` and
  is as wide as Inventor's (4 bytes). The reader rewrites a wide stream into the narrow form
  first (`brep::narrowed`).
- The four numbers: the version (23000 in the 2024 file, 23100 in the 2026 one, the numbers
  Inventor uses), 0, a count, and 2 in every `.smb`, 3 in every `.smbh`.
- The first text is `Autodesk Neutron` (Inventor: `Inventor`).
- The three f64 after the texts are 10, 1e-6, 1e-10 in every `.smb`. In a `.smbh` the first
  is a multiple of 10 that all `.smbh` of a design share (40 in `Lego.f3d`, 60 in the 2026
  file), so it is not the millimetres per unit it is in Inventor and in a `.smb`. What it
  counts is not known; the lengths of a `.smbh` are 10 mm per unit all the same ("Open",
  below), so the reader does not ask it of a `.smbh` (`brep::Parsed::of_history_blob`).
- A `.smb` holds the current model alone: `End-of-ASM-data` follows its records, with no
  history marker (`brep::Parsed::of_model`). Every `.smbh` holds a `history_stream` record
  (15 of 15 in the two files, no `.smb`).
- **The history behind the model.** Behind the history marker of a `.smbh` stand the states
  of the model as in Inventor (`docs/inventor/FORMAT.md` "The history behind the model"):
  undone and put back one by one they give the bodies after each step of the component's
  history (`brep::read_steps`, `autodesk2sc FILE --history-steps`). The first state holds no
  body; the second is the first feature that makes one. `Pen Cap` of `CAM Turning Pen Assembly.f3d`: step 2 is its revolve, step 3 its
  thread; `Head` of `TinyEngineer.f3d`: step 9 equals the history built up to `Extrude6` in
  volume, area and box. In a component whose body was moved in from another one
  (ComponentFromBodies) step 2 is that body as it came. No record of a state that names its
  feature was looked for: `tools/fusion_depart.py` pairs steps and features by their measures.
- Nothing follows the end marker.
- A `body` record's identifier (its second field; Inventor: the number its body descriptor
  names) is -1 in most `.smb` blobs, so bodies are told apart by their record numbers
  (`brep::read_bodies`). In a `.smbh` the bodies the design names carry a number of their
  own there, which is how the design streams point at them (section 3, "Bodies").

**The tag `09`** is a text with a u32 byte count in front, as the tag `12` is: with it the 30
blobs that hold it end exactly at their end marker. All 143 values stand in a
`t_spl_subtrans_object` record (the T-spline a `t_spl_sur` surface was made from): 139 start
with `#TS0200` and go on as lines of text (`degree 3`, `cap-type G1CAPS`, `star-smooth`), 4
start with numbers (`0 73`, `0 115`). The longest seen are over 100 KB. First file:
`Reciprocating Motion.f3d` (all 46 of its `.smbh` read with it). The reader takes it as a
text and skips it. A body of `t_spl_sur` faces is carried over in the three measured:
the bodies the Forms of `2-16 End Result Sample File.f3d` (32 faces), `4-6 Sample
File.f3d` (6) and `5-3 Exercise File.f3d` (15) keep ("Form"), written as STEP, are in
SolidCraft 0.68.0 the solids their `.smbh` stores (volume, area, box, centre of mass).

The records have Inventor's names and fields: `autodesk2sc FILE.f3d --emit step -o DIR` reads
every body of every `.smb` with Inventor's record readers. Of the 16 `.smb` of the two files,
12 hold closed bodies (1 to 17 each; one of 17 solids with 2918 faces), written as one STEP
for each blob; SolidCraft opens all 12 with the body counts the reader gave. 113 bodies are
not closed (faces without a partner edge: sketch profiles or surfaces, most of one face), and
4 blobs hold only such bodies. No record was refused as malformed; the one kind not carried
over is `spline-surface (VBL_SURF)`, as in Inventor.

The tags alone: `python3 -I tools/fusion_solids.py FILE.f3d` walks every blob (both widths, the
`.smbh` too); all 31 end exactly at their end marker with no tag outside Inventor's table.

Open:

- **Which bodies are the design: the current model of the `.smbh` blobs** (two files by
  their shape; the corpus by what the reader gives, "The rule on the corpus" below). Read as a model (the records before the history
  marker) with 10 mm per unit, whatever its first f64 says:
  - `Lego.f3d`, its one `.smbh`: one closed body of 67 faces, 31.8 x 15.8 x 11.3 mm,
    2453.19 mm3 in SolidCraft: the 2 x 4 brick of the preview (a real one is 31.8 x 15.8 mm
    and 9.6 + 1.7 mm high). So the unit is 10 mm there too, and the 40 is no scale.
  - the 2026 file, its 14 `.smbh`: ten hold closed bodies and nothing else (eight of one body
    with 138 or 150 faces, the two shapes four times each: the upper and lower legs of a
    four-legged robot; one of 34 faces; one of five bodies with 2909 faces), four hold no
    closed body. No body of any of them was refused as not closed.
  The closed bodies of a `.smb` are something else: in `Lego.f3d` three small cylinders with
  a hole (6.3 x 6.3 x 8.1 mm, 4992 mm3 together: the three tubes under the brick, bodies a
  feature of the timeline used), beside 11 bodies that are not closed. What a `.smb` is for
  (tool bodies, sketch profiles) is not decoded.
  `fusion_core::design_blobs` applies this for each component, to the bodies it lists
  (section 3, "Bodies"), and for the whole design (the blobs with a history when the design
  has any, else all of them) only where the design streams are not read. `autodesk2sc FILE
  --emit step` writes those, for each design of a `.f3z` (`fusion_core::designs`).
- **The rule on the corpus** (2026-12-02; every `.smbh` of the 2491 designs, the f64 set to
  10 in a copy, read by `autodesk2sc --emit step`; not measured in SolidCraft):
  - 12290 blobs in 1826 designs. 11720 give closed bodies and no body is refused (9014 one
    body, 1033 two, up to more than five); 376 give closed bodies and refuse others; 194 give
    none (180 hold no closed body, 14 stop at the tag `09`). 2738 hold approximated faces
    (tolerance above 0).
  - By design: 1566 read clean in every blob, 248 have something refused, 12 give no solid.
    665 designs have no `.smbh`: 503 only `.smb`, 162 no blob at all (next point).
  - **Designs with only `.smb` blobs** (503; every `.smb` read as it is): 7233 blobs, 7060
    give closed bodies with nothing refused (6027 one body), 85 give closed bodies and refuse
    others, 88 hold no closed body. By design: 435 clean, 34 with something refused, 34 no
    solid. 320 of them have one blob, 123 five or more. So a design without a history blob
    keeps closed bodies in its `.smb`; the design streams list them as its components'
    bodies (section 3, "Bodies").
  - **No blob at all** (162): 109 are the `.f3z` archives themselves (`Manifest.json`,
    `DesignDescription.json`, the designs as members); 53 are designs with an empty
    `Breps.BlobParts`, most with a `RedirectionsStream.dat` (assemblies of other designs,
    presumably). So of 2382 designs 2283 give closed bodies one way or the other.
  - Why a body is refused, by blobs: not closed 260 (surface bodies, most likely); lump with
    several shells 55; shell without face 31 and `wire` 31 (sketch or wire bodies); spline
    surface `cyl_spl_sur` 21; body without lump 15; an edge shared by more than two faces 15;
    edge or vertex off its spline surface 21; coedge partners running the same way 9;
    `VBL_SURF` 5; malformed `tvertex-vertex` 4; vertex off an `intcurve-curve` 3. All are
    reasons Inventor's corpus knows too; none of the record names new with Fusion
    (`t_spl_sur`, `loft_spl_sur` ...) is among them, so those did not occur on a face of a
    closed body's current model or are read.
  - Of the edges shared by more than two faces most are at faces that lie inside the material of
    the solid, in 9 designs (`docs/inventor/FORMAT.md` "Faces inside the material"); one body
    has a loop that runs there and back along the edge, and two are not explained (the end of
    "Edges where the body touches itself" there).
  - The outcome does not follow the first f64 (every value from 0 to 230 reads).
  - Blobs outside `FusionAssetName[Active]` (`AggregationAsset` 200, `FusionAssetName` 150,
    `MfgWorkingModel…`, `FlatPatternAssetSubType`) were read alike; whether they are the
    design, a copy for another workspace or an older version is open.
- **Which blob holds a component's bodies** is answered by the design streams (section 3,
  "Bodies"): a component's `.smbh` when it has one, else its `.smb`, and in either only the
  bodies the stream lists (`fusion_core::design_blobs`). The corpus numbers above are of
  the choice for the whole design, which differs in the 15 designs that mix components with
  and without a history, and wherever a blob holds bodies the stream does not list.
- No volume from Fusion itself was at hand, so the numbers SolidCraft measures on the STEP
  files are not compared with anything yet.

**Damaged rims.** Six bodies of the `PrintNC V4` designs hold holes whose rims have lost arcs, and
stay refused (`intcurve-curve (vertex off the curve)`). In `PrintNC V4 Woodcutter V4.0.38.f3d` the
rim of a hole of radius 1.3 mm about (-16.1957, -0.3148, -35.75) is written as two edges on
quarter arcs (records 7809 and 8296), end to end by their vertices; the two quarters between
them are not there. Each of the two vertices lies in the middle of the chord of a missing
quarter, 0.919 mm off both of its curves' ends, and states no tolerance. The rim about
(16.1957, -0.3148, -38.51) has three quarters and one such vertex. Nothing in the body says
where the missing arcs ran, but the circle does; that is a repair, not a reading.

## 3. The design streams

A segment folder (`Design1`, `FusionDesignSegmentType1`, ...) holds two members that belong
together: `BulkStream.dat` is one object after the other, `MetaStream.dat` is their directory
(classes, object ids, offsets). They are not Inventor's segment streams: no text
`RSe Meta Stream Version`, no compressed block. Everything is little-endian; a text is a u32
count and that many bytes (ASCII, "s8" below) or that many UTF-16 units ("s16").

`python3 -I tools/fusion_design.py FILE [--objects]` prints what this section describes (the
study tool; `--objects` lists every object with its class); `autodesk2sc FILE --structure` is
the reader's own print. On every third design (786, stream versions 2 to 8) the two give
the same components, blob lists and occurrences (16768) with their transforms; the reader
finds 88 component names the printer does not (stream version 3, where the root component
ends with a reference that names its class).

Counted on 2026-12-02 over the 2382 designs of the corpus (the `.f3d` files and the designs
unpacked from every `.f3z`). 2346 have a design segment in a folder `FusionAssetName...[Active]`
and are the base of the counts below; the other 36 have theirs in `FusionAssetName` without
`[Active]` (another workspace's folder has the mark: section 1, "The asset folders") and
are read the same way since 2026-12-18, without being in these counts. Counts "of 2336" leave out ten designs whose folder
is `FusionAssetName_2[Active]`.

### MetaStream.dat

In this order; all 2346 parse to the last byte this way.

1. s8 the segment's name (`Design`, `FusionDesignSegmentType`), u32 (0 or 1), s16 a GUID of
   zeros.
2. The stream's version, in one of two forms: 4 bytes (two that differ from file to file,
   then `00 08`) and a u32 version; or u32 1234, u32 version, two u32 not decoded. Versions
   seen: 2 (2 designs), 3 (255), 4 (310), 5 (922), 7 (16), 8 (841). The version decides how a
   reference is written ("References").
3. s8 the name again, s8 a module name (empty or `Fusion`), u32 1, u32 0.
4. **The classes**: u32 count, then for each class s8 its GUID as text (36 characters, upper
   or lower case), s8 the GUID of its base class (empty for a root), u32 the class's version,
   s8 a module name (`Component`, `Body`, `Fusion`, `CommonData`, `Geometry`, `Scene`,
   `MSketch`, ...; no class name is stored), u32 count and that many u64: the ids of the
   objects of exactly this class. 90 classes in the smallest design, over 400 in large ones.
   The class versions rise with the release (the component's 10 to 23), the GUIDs stay.
5. u32 count and u64 ids: the root objects (`AssetSettings`, `ComponentsRoot`,
   `ComponentInstancesRoot`, `UnitSystems`, `BodiesRoot`, `SketchesRoot`, ...).
6. **The index**: u32 count, then (u64 object id, u64 offset in `BulkStream.dat`), in rising
   offsets; an object ends where the next begins.
7. A second index of the same shape: for the objects that have a second part (a component
   has), the offset of that part, which starts with a header of its own (`03 00 00 00`, the
   base class's number, the id).
8. u64: the next free object id.
9. **The other designs** this one refers to: u32 count, then for each a u64 key, s16 GUID,
   s16 GUID, s16 a URN (`urn:adsk.wipprod:fs.file:vf.<id>?version=N`), s16 GUID, u32 (0 or
   1). Absent in 557 designs (the member ends after 8), present and empty in most others.
10. In 841 designs a rest of 37 or 53 bytes: u32 count and (s8, u32) pairs (`Application` 2,
    `Server` 6).

### An object in BulkStream.dat

- u32 3; three ASCII digits: 256 + the index of the object's class in the class table (all
  10.6 million objects of 2336 designs); u64 the object's id, as the index has it; s8 a name,
  empty except for roots (`ComponentsRoot`, `rootInstance`, `BodiesRoot`).
- Then the fields of the class, one after the other with no tags and no lengths: u8 flags,
  u32, u64, f32, f64, s16 texts, lists (u32 count and the elements), references. Which
  fields there are follows the version of the class and of its base classes, so a reader has
  to know each layout; below, only the parts that were worked out are given, the rest of an
  object is not decoded.
- Some classes carry named attributes inline: u32 count, then s8 name, s8 type
  (`IntrinsicMetaTypebool`, `IntrinsicMetaTypeuint64`, `IntrinsicMetaTypeHString`,
  `StrongRefMetaType`) and the value (occurrences from base version 10 on: `GatedByParent`,
  `ResolutionTime`, `SelfGated`).

**References.** A null reference is one byte `00`. Otherwise, by the stream's version:
Whoever looks for references by their byte 1 passes over the object's own id where a
part repeats it: `2c 01 17 00…` (`PrintNC` B1, object 1507628) reads as one to the object 23.
So does an id whose lowest byte is 1, one in 256: behind the class number of a part's head
the selection 4097 (`03 00 00 00 "261" 01 10 00…`, `multi_channel_assembled_v3.f3z`) reads as one
to the object 16. Only the head tells it from a true reference to 16 with the same bytes.

| Form | Bytes | Seen |
|---|---|---|
| plain | `01`, u64 id, `00 00` | versions 2 and 4 to 8 |
| with class | `01`, u64 id, s8 the target's class GUID, `00 00` | version 3, every reference |
| into another design | `01`, u64 id, `01`, u64 key, `00`, s8 class GUID, `00` | versions 5 to 8 |

The key of the third form is a key of the MetaStream's list of other designs; the id is an
object id of that design (3, its root component, in 3565 of 3885 occurrences). Versions 2 to
4 write a reference into another design differently (`01`, id, `01`, `00 00 00 00`, an s16
GUID, ... in version 4): not decoded; these are the occurrences not read below.

`01` and eight zeros is no reference to object 0, the root (`23FD63FB`, in every one of 2432
designs): it is a flag, a count or the end of an id. Records repeat their own id near the
end, and an id from 256 to 511 ends in `01` and six zeros there, so a search for references
finds a false one to the root in each selection with such an id (411 in `05-0404 - Vise with
Hard Jaws.f3d`).

Lengths in the streams are centimetres, as in the blobs (10 mm per unit): the box stored for
the body of `Lego.f3d` is 3.18 x 1.58 x 1.13, and the translations of `Engine Assembly .f3z`
are inch values in centimetres (2.54, 3.302, 4.318, 4.826, 6.858).

### Components

| Class | GUID | Module |
|---|---|---|
| component | `E03784ED-5E19-4E14-B9F2-3B07017018CD` (base `42054630-20A0-40E1-B969-CFE9E742F5C9`) | Fusion (base: Component) |
| a component's occurrences | `904F885E-D859-4755-A7EF-6EBED8732FAD` | Component |
| root `ComponentsRoot` | `BC84911E-A581-4E51-ABE4-B0F681CFED06` | CommonData |

- Every component of the design, the root included, is one component object (26343 in 2346
  designs; 1364 designs have one). `ComponentsRoot` lists them: s8 name twice, u32 count,
  references.
- **Name**: the last text of the object, an s16, followed by `00` and a reference to the
  root occurrence (root component) or `00` (any other). The root component's name is the
  document's with its version (`Lego v1`, `(Unsaved)`), the others are the browser's (`Cube`,
  `HIPLEG_real(Mirror)`). Searching backwards from the end finds it in 25896 of 26343; the
  other 447 were not looked at. In front of it: two GUIDs as s16, each after a reference; a
  material name (`PrismMaterial-018`) with two GUIDs; in recent class versions (23) a
  `Part Number` text and a date. The first part holds references to the component's
  one-of-each objects (origin planes and axes `XY`, `X`, `O` of module Geometry, the sketch
  and feature containers), the second part to its body containers.
- **Children**: one object of the class "a component's occurrences" (class version 1
  everywhere) for each component. It ends with a reference to its component (26303 of
  26343) and holds references to the occurrences placed in it, each once or twice (4465
  and 3549 of the lists that hold any; 18329 hold none). The fields around them differ
  from file to file within one class version and one stream version, so they follow
  something else (a base class's version, most likely) and are not pinned down. Seen after
  the header:
  - `00`, u32 (0 or 1), `00 00`, u32 count, references, then when the u32 is 1 a u32 count
    and (reference, u32 1) pairs, then the component (stream versions 5 to 8; the pairs
    name the same occurrences in most, others in 1602 lists); empty: 15 zero bytes;
  - the same without the count and the lists when the u32 is 0 (stream versions 3 to 5;
    empty: 11 zero bytes), and with a list and no pairs when it is 1;
  - `00 00 00`, u32 count, references, u32 count, pairs (no u32 in front);
  - two more references (to objects 4 and 1) in front of the component.
  The reader therefore takes every well-formed reference to an occurrence object in the
  list as "names it" (`structure::references_to`).

### Occurrences

| Class | GUID | Module |
|---|---|---|
| occurrence | `CE2913AA-CFE0-4F04-9102-24424ED3BCFA`, version 2 everywhere (base `D4CBC599-0FFB-4D32-BF14-A7F0AFA25013`, versions 5 to 11) | Component |
| root `ComponentInstancesRoot` | `D50DCC35-42CC-4E7D-9B81-4EB8252712D0` | CommonData |

`ComponentInstancesRoot` lists every occurrence of the design, of every level (the root
occurrence first in the files looked at). An occurrence is of one component and is placed in one component; a nested
occurrence is not stored for each path, the tree follows from the components (as in
Inventor). Layout, the parts that hold in every version:

1. Header; the name is `rootInstance` for the one root occurrence, else empty.
2. `01`, u32 count (1; 2 in 18 occurrences, the second reference the same component
   of another design: not understood), the reference(s) to **the component**.
3. A middle that changed with the base class's version: u32 an index among the occurrences
   of the same component (from 7 on); flags; from 8 on a list of six s8 names (`Appearance`,
   `Geometry`, `PhysicalMaterial`, `Properties`, `StructureChange`, `Transform`) and a text
   `1_<id>`, from 10 on the three named attributes instead; **the number** the browser shows
   after the colon (u32: 1, 2, 3 ... for `Name:1`, `Name:2`; 0 for the root); two s16 GUIDs
   (the second is another text in parts that came from an electronics design:
   `SparkFun-Clocks|511|HC49US|...`); from 10 on `01`, u64, `00 01`, u32, `00`; in version 11
   a copy of the transform in front of the GUIDs. Not needed for the structure; the number's
   place differs by version and is not pinned down for all.
4. The reference to the component again (found by searching backwards for it), then:
   - u8: 1 = the transform is the identity and no matrix follows; 0 = **16 f64 follow, a
     4x4 matrix by rows**, the translation in the fourth column (centimetres), the last row
     0 0 0 1 (all 39968). The 3x3 part has determinant +1 in 39947 and -1 in 21 (mirrored).
     It is the placement in the parent component.
   - s16: **a name of the occurrence's own** (`Board:1`, `HC49US:Y1`), empty in 51482 of
     53521; when empty the browser's name is the component's name, a colon and the number.
   - s16: for an occurrence of another design the first GUID of that design's entry in the
     MetaStream (in occurrences of the older reference forms, which are not read, that GUID, `_`
     and the URN); else empty.
   - `00`, then a reference to **the parent**: the "a component's occurrences" object of the
     component it is placed in (all 51254), null for the root occurrence.

Read this way: 53521 of 54318 occurrences, to the last byte in all but two (84 bytes left);
every occurrence of 2214 designs, each of which has exactly one root. Not read: 797, by
stream version 2: 89, 3: 393, 4: 281, 5: 6, 8: 28 (the older forms of a reference into
another design, mostly; the 89 of stream version 2 are every occurrence of its two designs:
their layout is another, not looked at).

**An occurrence its parent's list does not name is not in the design: the timeline removed
it.** 874 occurrences (107 designs; `Reciprocating Motion.f3d` 14 of 68) name a parent whose
list holds no reference to them, though `ComponentInstancesRoot` does. The object stays in
the file because the timeline still needs it; "The timeline" below has the rule and its
counts (870 of the 874 follow from the timeline's items), "The display scene" the second
witness (the scene has the placement of 1705 of 1768 listed occurrences and of none of 43
unlisted ones). The list is not cut short by its layout: an emptied list keeps its count
field with 0 (`Shifter_Cover v6.f3d`, list 1843: `00`, u32 1, `00 00`, u32 0, the
component). Visibility (the light bulb) was not looked for; the feature Ground `21E03EC1` is in
"Entries that make no geometry".

### The timeline

| Class | GUID | Base |
|---|---|---|
| timeline | `B65B5682-9355-44C7-8AFC-823058C4A36B` | `98542EB9-A4F2-4137-A808-DBB5B3CD6159` |
| a component's items | `3A6D1E62-99F8-4E32-BAAA-DBA0A2CFB27C` | |
| owner of the two, one for each component | `C3423E04-7E85-4B44-8E31-A5FA9C100052` | |
| creation item of an occurrence | `2D6E13A1-BBEF-4FB3-9277-00D99F634136` | `D0D7E795-ECF7-48A8-A7A3-F983C5A29F8B` |
| state of an item | `6CCF41D5-40BE-48ED-A834-18F3EAED6C57` | |
| feature that makes a component | `54F9ACE8-B5B8-4A6E-B582-64F629511DE4` | `BADF6309-013D-48F0-9AB0-0C05FB086CF4` |
| feature Remove | `D3DC9613-9714-4DBE-99C4-0A76DB3327F1` | `BADF6309-...` |
| feature that puts an occurrence back | `D57B1A22-9D5A-4D7D-A909-E08C579612CA` | `54F9ACE8-...` |
| an occurrence path with its history | `549FBB80-B890-473E-A5C0-415D3D9BF4E6` | |
| the features, without their parts | `2F4C1849-1A5A-4F6C-A086-8DD445CBF94B` | |

All of module `Fusion`. Only what decides which occurrences exist is decoded; 1867 of the
2346 designs have a timeline that holds items.

- **Timeline**: header; `00 00`; a reference to its owner; a byte (1; 0 when empty); u32
  count; that many references, the items in order (features, and their parts: a sketch's
  and an extrude's own objects are items too). All 2151 that hold items read to the last
  byte. Each component has one (37 bytes when empty); the items of the whole design are in
  the root component's, or in that of a component with a history of its own
  (`PrintNC-V3.0.f3d` has two that hold items).
- **Owner**: holds u32 count and (s8 name, u64 count), the component's features by kind:
  `DcCreateComponentMetaType`, `DcPlaceComponentInstanceMetaType`,
  `DcPasteInstanceMetaType`, `DcDerivedPlaceComponentInstancesMetaType`,
  `DcMirrorComponentMetaType`, `DcDeleteInstanceMetaType` (the Remove feature),
  `DcDeleteBodyMetaType`, `DcSketchMetaType`, `DcExtrudeFeatureMetaType`, ...; then a u64, the counter of parameter
  names ("The history"), a list of references to the
  occurrence paths, and at the end its timeline, its item list and its component.
- **Creation item** (87 bytes, 88 with three flag bytes, 247 in stream version 3): header;
  `00 00`; a reference to **the occurrence**; **the flags**; a reference to its state
  object; `00`; a reference to the feature that made the occurrence; a second header (u32 3,
  three digits, its id, an empty s8); a reference to the item list of the component the
  occurrence was made in. 35482 in the corpus; an occurrence has one for each time a
  feature brought it into a component (two or more for 1650 occurrences).
- **Flags** of an item, in front of the reference to its state object: `00 00` (87-byte
  items, stream versions 3 to 5) or `01 00 00`. Not clear on 54 creation items (`01 01` 12,
  `01 01 00` 26, `01 01 01` 16), none of whose occurrences is listed, and on 4 Remove
  features, whose occurrences are listed: the item is not in effect ("Suppressed and rolled
  back" says it of the features). Samples:
  `out/fusion-extracted/946b88961450785ccaed/9.f3d` (occurrences 7995, 8176, 8182 beside
  their listed successors 25216, 25415, 25421), design 49 of `fc149a5a7d76ad524c1d` (a
  Remove with `01 01 01`, its occurrence 210 listed).
- **Remove** (270 bytes and up): header; `00 00` (`00 01 00 00 00 00` in two class
  versions); u32 count and references to the features that go with it (joints); two u32
  (the second counts a list seen with one entry: an occurrence, a matrix, a component); **a
  reference to the creation item it removes**, which ends where an s16 GUID starts (zeros
  in most); `ff ff ff ff`; s16 the name `RemoveInstance` (`Exemplar entfernen` in two); u32
  its number; then an item's end (a reference, the flags, the state object). 2726 in the
  corpus; the reference in front of the GUID is a creation item in every one.
- **Put back**: the feature made when an occurrence is dragged into another component. It
  refers to the Remove that took the occurrence out of the old one (1904 of 3171; the others
  to none) and twice to the creation item it stands for, a new one in the new component's
  item list. Dragged back, it names the old creation item again (design 5 of
  `ee21fb41775594f51cd7`, occurrence 28437: creation items 28438 and 30380, Removes 30382
  and 38277, put-backs 30386 and 38281, the last naming 28438; the occurrence is listed).
- **Occurrence path**: u32 count and references to the occurrences from the root down, the
  root component, then for each feature that touched the path: a byte (1 = there, 0 = not
  there), a byte, a reference to the feature, and `01` or `00` with 16 f64 (the placement
  after it). The entry of a Remove has 0 (`Shifter_Cover v6.f3d`, object 2932, path 400,
  1893, 2925). Read on three designs only, not surveyed.

**Which occurrences the timeline leaves.** A creation item counts when a timeline lists it
and its flags are clear; a Remove and a put-back likewise. An occurrence is in the design
when one of its creation items counts and was put back, by features other than the one
that made it, at least as often as it was removed (`structure::left_by_timeline`). Against
the lists, over the 33242 occurrences of the corpus that have a creation item:

| | the timeline leaves it | the timeline removed it |
|---|---|---|
| listed by its parent | 32364 | 4 |
| not listed | 4 | 870 |

Of the 870: 801 by a Remove, 54 by flags, 15 by a creation item no timeline lists (the
feature was deleted: `PrintNC-V3.0.f3d` 9, designs 5 and 7 of `ee21fb41775594f51cd7`). The
20279 occurrences without a creation item (each design's root occurrence, designs without
a history) are all listed. The exceptions, both open: design 5 of
`out/fusion-extracted/968bf7af111cbf3b6328` (occurrences 25544 to 25550, of another design,
in the root: clear creation items in the timeline, no Remove, not listed) and
`VZ330-AluZ-BedWago.f3d` of `VzBoT3D__VzBoT-UserMods` (occurrences 4458 to 4473, listed,
their creation items in no timeline). A rolled-back timeline shows in the flags of its items
("Suppressed and rolled back").

Of the 797 occurrences that are not read, a list names 700 and none names 97; these 97
are not told apart yet.

**A component with bodies that nothing places** is one the timeline removed with its
occurrences: in the 73 files of the corpus that left such components out (317, with 1392
bodies), 271 are placed by removed occurrences alone, directly or through removed
components, and the other 46 by mirrored occurrences, which the importer does not write;
none is left that no occurrence places.

### The history: features, parameters, sketches, extrude, fillet

Read with `tools/fusion_history.py FILE` (features in order, parameters, each sketch's
placement and entities, each extrude's header and profile, each fillet's edge sets). `fusion_core::history` reads the part that
is imported ([MAPPING.md](MAPPING.md) "History"). Class
versions are those of `MetaStream.dat`; "stream" is the stream version. Short GUIDs are
the first group; the classes are of the modules `Fusion`, `MSketch` and `Geometry`.

| Class | GUID (first group) | Base |
|---|---|---|
| the features in order | `2F4C1849` | |
| parameter | `7A6A3D31` | |
| parameter item (a feature's or dimension's slot for one parameter) | `D91D429C`; `A085449A` (counts and distances of a sketch pattern), `E5460B7B` | |
| a component's parameters by name | `E276745D` | |
| container of the parameters | `B0556F58` | |
| sketch feature | `8DA771B7` | |
| sketch (`MSketch`) | `44A64366`, listed by `3A7E4411` (`SketchesRoot`) | |
| a sketch's placement | `7B6C3C2D` | |
| plane selection of a sketch | `5A1BF548` → frame `CC54ECAD` → `CB4F4CC2` → `90055C05` (u64 at 21: the plane's object id) | |
| origin plane | `8D424E29` (s16 `XY`, `XZ`, `YZ`) | |
| sketch point | `C2CEDAE7`; subclass `00D157C2` | |
| what meets at a point | `362B7EC3` | |
| sketch line | `DCA267ED`; `AE42BAB6` (a spline's handle), `58751243` (an ellipse's axis), `F279874A` (a side of a spline's control polygon), `16DEFC4D`, `EA3B930A` (a side of a text's box) | |
| sketch circle and arc | `F0130424` | |
| sketch spline | `D82E012F`, with its curve object `F81C561A` and `2243F105`; `EE518F9E`; a conic `111A78C2` | |
| sketch text | `E0618268`, its box held by the constraint `8B369926`; older `F0B1AFA3` ("Extrude", "A sketch text") | |
| sketch ellipse and elliptic arc | `FF23079A` | |
| sketch constraint | `60403D47`; subclass `40800FB9` | |
| sketch dimension | `8C780195` (linear), `664AD49F` (diameter) | |
| extrude | `DD405BC2` | `3FED63D9` |
| an extrude's profile | `2CA5A1CD` → selection `4BD53E5A` → pieces `0D57BD2F`; `5662F619` (a profile that is not sketch curves) | |
| record of a body a feature makes | `D26351F0` | |
| box, cylinder, sphere, torus, coil | `F193B033`, `6AA4C36C`, `04A353F2`, `13BE0EF0`, `DB2E4EDC`; the definitions of the first two `CAA90BED`, `92112554` | |
| fillet | `A07D5F17` | |
| a fillet's edge set | `4A557CE2` → holder `2CA5A1CD` → one selection `5662F619` for each edge | |
| a selection's recipe (`EntityTracking`) | `7ACC2A03` | |
| a selection's copy of a straight edge, of a circular edge | `50AEE8B4`, `B0B3FA59` | |
| a selection's copy of an edge on an ellipse, on a spline | `98E8921B`, `2319971D` | |
| other copies a selection holds | `C46D3EEB` (a face), `CD57BC48`, `E03784ED` (not read) | |
| timeline group | `A917FE80` | `CB844AB6` |
| Shell | `E8063467` ("Shell") | |
| Thicken | `BCE0AD0E` ("Thicken") | `2EDC2536` |
| base feature | `D7015B81` | `2FCB0587` |

#### The features in order

- **Feature list** `2F4C1849`: header; `00 00`; a reference to the owner (`C3423E04`,
  "The timeline"); u32 count; that many references, the features in order (not always
  the timeline's: "Which component a feature belongs to"), without their parts. Each component has one; exactly one of a design holds
  entries (1864 designs; 480 of the 2344 surveyed have none: "Designs without a
  history") and it covers every component. 99016 features in all. The timeline's list holds the same features with their
  parts between them (parameter items, selections, placements); its count is at least the
  feature list's in 1837 of 1838 designs.
  **An entry can be null** (`00`, one byte, not the 11 of a reference): the root design of
  issue 16's `FlangeCutter.f3z` (stream version 8, object 36) lists 818 entries, the last
  three null (the object ends `... 01 50 05 0f 00 00 00 00 00 00 00 | 00 00 00`: 815
  references of 11 bytes, 3 bytes, nothing behind them; 8968 bytes after the count, 30
  fewer than 818 references); the corpus check refuses no list for it. So the count is of
  entries, and its only bound is one byte an entry. What a null stands for is not known
  (a lead: the design's 13 components linked from other designs); that it is no feature is
  inferred, not proved: the reader leaves it out. With that list read,
  the design's one ComponentFromBodies (object 445595) is found: its selection names the
  body record 234315 (pair `01 01`) of the body 159 of `LegGussetTube`, and the STEP files
  of that body and of body 158 of the new component `Leg Gusset 1` (occurrence 445576 in
  `LegGussetTube`, the identity) are the same but for the name: "ComponentFromBodies",
  "The body is stored twice".
- **The owner's table of kinds** (s8 `Dc<Kind>MetaType`, u64) counts names given, not
  features alive: at least the list's count in every design (extrudes: 20254 in the
  tables, 15179 in the lists). The u64 after the table is the counter of parameter names
  (11 in a design whose parameters are `d1` to `d11`).
- **A feature's name**, near its end: `ff ff ff ff` in a sketch feature (a u32 in an
  extrude: meaning open), s16 the kind's name in the language it was made in (`Sketch`,
  `Extrude`, `Esboço`, `Extrusão`), u64 its number (1, 2, ...: `Sketch1`), s16 the user's
  name (empty when not renamed: `extrude base`, `Link`), then flag bytes and the state
  objects. Read by search in the tool, not by layout.
- **Kinds in the feature lists** (features, designs), named by their s16 name:
  `54F9ACE8` component made or placed 24955/661; `DD405BC2` Extrude 15179/1079;
  `8DA771B7` Sketch 10112/1133; `D7015B81` BaseFeature 7352/999; `8DFDD543` Joint 4823/304;
  `A07D5F17` Fillet 4340/673; `D57B1A22` PasteInstance 3169/217; `F757D611` Chamfer
  2617/541; `428B5C6E` component inserted from another design 2504/269; `8EE00B00` Position
  snapshot 2301/284; `64E40C8E` Move 2275/251; `29EF07D3` DeleteFace 2207/160; `D869265F`
  WorkPlane 1612/367; `2A94257F` Combine 1341/262; `AA8B3D40` As-built joint 1313/230;
  `66E375EA` DerivedInstance 1244/78; `D087EFE5` OffsetFaces 1173/222; `A917FE80` timeline
  group 1061/344; `D3DC9613` RemoveInstance 822/105; `BA3059E4` PasteBodies 731/115;
  `AE12AD3F` RectangularPattern 675/71; `1C037A07` Hole 667/194; `56225BC7`
  ComponentFromBodies 663/158; `4A782808` RemoveBody 593/120; `65CA3206` Split 485/180;
  `D1728651` Mirror 467/191; `584D9526` Thread 416/124; `21B67709` MoveFace 397/96;
  `E3849A15` Revolve 388/152; `11F1A5CE` CircularPattern 326/135; `21E03EC1` Ground
  305/162; `71BBEDD5` MirrorComponent 163/58; `F4163A07` Draft 137/54; `E8063467` Shell
  125/72; `FCBB1707` Sweep 97/46; `99F6967E` base mesh feature 93/23; `02E8AA49`
  JointOrigin 93/40; `D45FD6C4` Scale 90/39; `0EE4A83E` Canvas 88/44; `C3A9ECCE` Emboss
  85/59; `F193B033` Box 85/35; `B6678572` Loft 83/53; `8ACBA2E5` ExternalDerived 81/42;
  `2C122D9F` SurfaceDeleteFace 80/7; `E8816367` RectangularComponentPattern 78/17;
  `6AA4C36C` Cylinder 76/32; `1339A425` Decal 75/14; `B1E5B971` DerivedBaseFeature 69/30;
  `73615646` Pipe 69/24; `6C90740C` Form 66/32; `359F7902` Align 65/22; `803DEC43` WorkAxis
  54/31; `5F40832C` WorkPoint 47/15; `D0F69AAA` GeometricRelationship 44/10; `B0EEF272` PCB
  40/36; `7C5886AE` SplitFace 37/8; `85B1FC69` CircularComponentPattern 36/13; `29098FE8`
  MotionLink 30/16. Rarer (26 and fewer), by their name text: `BCE0AD0E` Thicken ("Thicken"),
  `16722593` SurfaceStitch ("Stitch"), `BF77AE1A` SurfacePatch ("Patch"), `1589BC73` SurfaceOffset,
  `D2BCAE08` SurfaceExtend, `FF1741AE` SurfaceTrim, `BB4EDD5D` SurfaceRuled, `82824A10`
  CopyPasteMeshes, `1CF7B9E3` sheet-metal bend, `E9290048` SnapFit, `0D9CECE3` Web ("Web"),
  `6050B41C` the older base mesh feature ("Mesh"),
  `49004167` BoundaryFill, `68691143` MeshRepair, `04CA8901` Lip,
  `BE693D4C` MeshReduce, `99F375B3` unfold group ("Unfold and Refold"), `827B3935` a package's custom feature
  (`ElectronicsPackageGenerator`, object 6336 of `5906 Proto Doubler PiCowBell.f3d`, class version 1,
  866 bytes: it names the features it holds together, each of which names it back, and changes no body,
  step 88 is step 87),
  `8DBAF917` (no name, 11). `7AFA0A65` ContourFlange is read ("ContourFlange"), so is
  `74479086` MoveBody ("Move").
- **Within reach**: the feature list holds only Sketch and Extrude in 49 designs (all of
  one component; streams 3: 9, 4: 10, 5: 9, 8: 21; 13 are one sketch and one extrude);
  in 34 of them every extrude is one side by a distance with a profile that is read
  ("Extrude", "Checked by volume");
  with Fillet and Chamfer 128; with WorkPlane, Hole, Revolve, Shell, the patterns, Mirror
  and Combine 191. 1079 designs have an extrude; 380 of them also a BaseFeature. Smallest
  samples: stream 3 design 15 of `out/fusion-extracted/641992bb91ff0366c027` (230 objects)
  and 16 of `a26a26d5165a618d0db8`; stream 4 `BooleanAdjacent.f3d` of
  `AutodeskAILab__Fusion360GalleryDataset/tools/testdata/common` (13 `Boolean*` files
  there); stream 5 design 21 of `09a07846423dc09621de`; stream 8 design 1 of
  `c548c7cd1103f0e1a0e4` (351 objects) and 13 of `43c180f4a9531a95f395`.
- **Timeline group** `A917FE80`: `00 00`, or `00 01` and a u32 0; then u32 its number, a
  byte (0 in 191, 1 in 31: collapsed, by the look of it), u32 count and references to its
  members, then its name. All 222 groups of 596 designs (every fourth of the corpus) read
  so. The feature list holds the members too, so the list is flat: the group stands just
  in front of its first member (213 of 222; a nested group later), its members follow in
  the list's order with nothing between them (213; in the other 9 only the objects of
  nested groups stand between). A group's members are of several components in 199 of
  the 222 (a component made and the base feature in it). A group holds no item list
  ("Which component a feature belongs to"), and the timeline `B65B5682` does not list it.
  Samples: `Completed Filter Design.f3d` of `autodesk-learn-dts-design-a-water-filter...`
  (objects 1473, the second layout, and 8545, 28 members), `Wallet_Challenge
  Exercise_CAD.f3d` (12357, 13102).
- **State of an item** `6CCF41D5`: after a reference, pairs of (reference to an item or
  part, u64); the u64 are times in microseconds since 1970 (`78 b5 3b c0 c4 3b 06 00` =
  August 2025), by the look of it when each was last computed.
  As read in 1170 states: after the empty name, u32 n and n × (body GUID, u64 time), two
  bytes, u32 n and n × (reference, u64 time) of what the item was computed from, then the
  item itself with its time. No input stands behind its item in the feature list.
- **The operations of a face: the table `5D89B935`** (one object a component's history;
  read in each of the 1837 designs of the files up to 4 MB, stream versions 3, 4, 5, 7, 8). After the empty
  name at offset 15 and `00 00`: with class version 1 or more, u32 n and n × (u64 object id
  of a feature, u32 k, k × u64 operation id); with every version, u32 m and m × (u64
  operation id, u64 object id of the feature); then 15 bytes, or 15 + 8k, not read. The
  operation ids are the numbers in the faces' tags (`generic_tag_attrib_def`, "The face a
  selection names"), there negative for a face the operation only trimmed. So each stored
  face names the features that made and changed it: `nut+bolt v1.f3d`, 301 is Extrude 248,
  304 Extrude 372, 306 Thread 415, 310 the base feature 500 of the moved nut. A few entries
  name an object that is no feature or is gone; 27 of 666 moved bodies have an id the table
  lacks.
- **Suppressed and rolled back.** Of the bytes in front of the reference to the state object
  ("Flags of an item") the last two say whether a feature is in effect; call them b1 b2.
  Counted over the features of the feature lists (1583 designs of the files up to 60 MB):
  - `00 00`: in effect.
  - `01 00`: **suppressed**. 377 features of 54 files, single ones between others in effect
    (`kbd67-case-minimalist-v7.f3d`, `Handregler_v132.f3d` 27, `Peloton.f3d`).
  - `01 01`: **rolled back**, 408 features of 35 files, 388 of them the last run of the
    feature list. In the timeline's order the items with b2 = 1 are exactly the timeline's
    end in 37 of the 50 timelines that hold one (`4-4 Sample File.f3d` 48 of 58 items,
    `MGB_3.f3z` 190 of 1092, `Monitor_5-Zoll.f3d` 168 of 1858): the marker stands in front of
    them. In 13 items in effect follow (`TechCNC_AP4060_25052026.f3d`,
    `BKHM12_BF12_Risers.f3d`, `umi_pen_end_effector.f3z`): not explained.
  - `00 01`: 14 features of 9 files, sketches and extrudes, most of them at such an end
    (`Storage Bin_Challenge Exercise_CAM.f3d`, `FlangeCutter.f3z`): as `01 01`.
  - **No stored face knows such a feature.** The operations of a feature (table `5D89B935`)
    against the tags of the faces of the `.smbh` blobs its design names, in the 104 designs
    (78 files) that hold one that is not in effect: of the features with `00 00` 10,566 made
    or trimmed a stored face, of the 799 others none. By kind, in effect against not:
    Extrude 4196 of 4438 against 0 of 228, Fillet 1095 of 1256 against 0 of 63, Chamfer 789
    of 798 against 0 of 21, RectangularPattern 523 of 541 against 0 of 29. (Only blobs the
    design names: `Storage Bin_Challenge Exercise_CAM.f3d` has a second design,
    `MfgWorkingModel`, with blobs of its own.)
  - Seen in solids: `ESP32_TouchDown_Case.f3z`, component `Bottom_Battery`: with its
    `Extrude17` (33867, `01 01`) the built history is short of the stored solid by just that
    cut (four holes of radius 1.25 mm, 1.6 mm deep, 10π mm³). `PrintNC V4 Woodcutter
    V4.0.38.f3d`, component `YRollerBrace`: the stored solid is the state after `Fillet1`
    (52407.876 mm³); behind it stand the pattern `YBraceOvalHoles` (3889383) and `Fillet2`
    (3889531), both `01 00`. `Powersports Water Pump
    Assembly.f3d`: "A Move that the stored body does not show".
  - A feature without a reference to a state object (658, nearly all groups `A917FE80`) has
    no such bytes. 7 features have the digits of an object's header there
    (`32 35 38`), a chance match: only 0 and 1 are flags.
  - Not known: what the byte in front of the two says; the object `12D00AC0` of the owner (40
    bytes: `00 00`, a u64, a reference to the owner), which holds 0 in 1259 designs and a
    large value in 579 and is no plain position of the marker.
- **Base feature** `D7015B81`: what a body that no feature computes hangs on (imports,
  direct edits). "Base features" below.

#### Which component a feature belongs to

A design has one feature list for all its components. **A feature's last reference is the
item list `3A6D1E62` of the component it stands in**; the owner `C3423E04` that ends with
that item list ends with the component ("The timeline"). On 162 designs 12,200 of 12,254
features end so; the others are the timeline groups and the unfold group `99F375B3`, which
hold none. A parameter item `D91D429C` ends the same way (29,086 of 29,089), which gives
each parameter its component.

Checked against the body records `D26351F0` (each names a body, and a body is in the
`.smbh` of one component) on the designs of several components of every fourth file: the
component of the feature is that of its bodies for Extrude 1042 of 1042, Combine 135 of
135, RectangularPattern 135, Split 112, Mirror 41, Revolve 36 and BaseFeature 1946 of
1947. The exception: base feature 172717 of `PositronV3.2.2_2026-01-26.f3d`
(`Positron3D__Positron`), whose records name bodies of the components 821 and 59029 (so
does object 1517 of `out/fusion-extracted/4493bbb4944cdf004a2a/79.f3d`): a base feature
can hold bodies of a component below its own.

A component with bodies and no feature of its own in the feature list has its features
in the timeline alone ("Features the feature list leaves out") or is of a design without a
history ("Designs without a history").

#### Features the feature list leaves out

**The feature list does not hold every feature.** A timeline `B65B5682` also lists
objects of feature classes that no feature list `2F4C1849` names. They are built like the
listed ones: their last reference is the item list of their component, they carry a kind
name and number, and the body records `D26351F0` name them as makers. What tells a
feature from the other timeline items (parameter items, selections, placements) is its
class: **every feature class derives from `A2052F46`** through the base GUIDs of the
class table (Sketch, Extrude, BaseFeature, `54F9ACE8`, Hole, ...; the timeline group
`A917FE80` does not, and is in no timeline).

Surveyed on the 134 files in which a component with solid bodies has no body-making
feature in the list (2091 such components with bodies in a blob, counted over all
designs of a `.f3z`): in 2089 the item list holds unlisted features, all of them in a
timeline, never in two; the other 2 hold none (`PrintNC-V3.0.f3d`, component 799456).
By what the unlisted features of the component are (components / files, smallest
sample):

| Kind | Components / files | Sample |
|---|---|---|
| Derived: a base feature of class `B1E5B971` (base `D7015B81`; named `Derived Base Feature`, `DerivedBaseFeature`, `Operación base derivada`), alone 697/26, with JointOrigin 118/18, Thread 12/6, Fillet and RectangularPattern 6/6. The component's occurrences are made by DerivedInstance, MirrorComponent or PasteInstance | 956 / 36 | `VoronDesign__Voron-Trident/CAD/native_assemblies/deck_wire_covers.f3d`, component 18517 |
| Electronics part, Sketch and Extrude only: the package of a PCB design (feature `B0EEF272` `PCB` in the root's list) | 363 / 34 | `adafruit__Adafruit_CAD_Parts/1487 NeoMatrix 8x8/1487 NeoMatrix 8x8.f3d`, component 2646 `1X03`: sketch feature 2721, extrude 2751, item list 2670; the feature list 36 holds only `54F9ACE8` and the PCB feature 235, the timeline 29 has 403 items |
| Electronics part, BaseFeature with Sketch and Extrude | 324 / 34 | the same file, component 1424 `WS2812B` |
| Moved: a BaseFeature that a listed ComponentFromBodies `56225BC7` of the parent refers to; alone 207/50, with JointOrigin 70/21, a few with Hole, Fillet, Chamfer, OffsetFaces, RemoveBody or Extrude after it | 291 / 69 | `Lab-05-build-a-bottom-up-component-assembly/4-2 Sample File.f3d`, component 561 `Oval`: base feature 624, ComponentFromBodies 623; with JointOrigin `paulsamuel-w-e__Fusion-360-Projects/Slider Joint Trial.f3d` |
| BaseFeature alone, no listed feature refers to it (3D models of electronics packages; occurrences without a creation item) | 70 / 12 | `MDMUZAMMIL-19__Fusion-360-CAD-ECAD/Fusion Electronics/Fusion with Eagle/Tutorial_4/tutorial4 v1.f3d`, component 421 `LED5MM` |
| The board of a PCB design: Canvas `0EE4A83E` (two in the sample), Sketch, the extrude `Board` of the outline, Sketch, the cut of its holes, which begins with a colour ("Extrude", "The named values"); the PCB feature refers to them. With Combine, Decal or JointOrigin 7/4 more | 31 / 31 | `1487 NeoMatrix 8x8.f3d`, component 242 `Board` |
| Box `F193B033` | 24 / 6 | `.../Fusion with Eagle/Tutorial_3/tutorial3 v1.f3d`, component 517 `DO41-10` |
| `PCBExtrude` (classes `2BB91A84`, `94B9F77E`), with `PCBHole` `3E2187AA` 4/2 | 23 / 6 | `.../Tutorial_1/Schematic practice v1.f3d`, components 366 `1-copper` (object 429) and 235 `Board` (325; its PCBHoles 741 to 867 are listed); "PCBExtrude and PCBHole" |

- **Not only these components.** Of the 5390 components of the same files that do have a
  listed body-making feature, 3301 hold unlisted features too: JointOrigin 2572,
  BaseFeature 564, RemoveBody 422, Move 125, Extrude 122, Derived Base Feature 84, Thread
  80, RemoveInstance 60, Chamfer 49, ReparentDecal 48, Fillet 31, RectangularPattern 18,
  DeleteFace 16.
- **A feature that changes bodies of several components has one object in each.**
  `Storage Bin _ Challenge Exercise_CAD.f3d` (`autodesk-learn-dts-design-a-storage-bin...`):
  `Hole 1` is object 15326 in the item list of `Side`, listed, and 15435 in that of
  `Side (1)`, unlisted, with the same name, number and length (707 bytes) and the next
  place in the timeline; `Hole 2` 15710 and 15819, `Hole 3` 16180, `Hole 1` of `Front`
  16797 and of `Back` 17158. The list holds the first of them ("One command, one feature
  in each component").
- `78B9DEFC` (`CreateComponent`) is a timeline item of a feature class that no feature
  list holds (584 in the first 60 of the files); `8DBAF917` (no name) 89.
- **Open**: whether Fusion shows the unlisted features in its timeline (the PCB design's
  are computed from the board file, by the look of it), and what the feature list's
  choice is. What is confirmed is the solids: built from its unlisted sketches and
  extrudes, in the timeline's order, a component gives exactly its stored solids in
  SolidCraft: all 139 electronics parts of Sketch and Extrude only in the 20 smallest of
  the 34 files, and the board of each of the 31 files that hold one made of canvases,
  sketches, the extrude of its outline and the cut of its holes.

**One command, one feature in each component.** A cut through the bodies of three
components is three features: each in the item list of its own component, with its own
object, profile holder and list of bodies. The feature list holds one of them; the others
are in the timeline only, mostly in the next places. The **GUID in front of the list of a
feature's parts** (s16 of 36 characters, `00 00 00`, u32 count and references) says which
belong together: zeros when the command made one feature, else the same text in every
object the command made. Read on the 673 files up to 20 MB (32 of them no ZIP):

- 49796 of 57347 features have the GUID, none more than one that is not zero. Of the 247
  groups of features of one class with one GUID that hold a listed and an unlisted
  feature, every one has exactly one listed; no two listed features of a class share a GUID.
- It ties features of different classes too (1542 GUIDs): a ComponentFromBodies or
  a PasteBodies with the base feature and the RemoveBodies it makes.
- **The place of a copy**: beside the features of its own component, the timeline puts it on
  the same side as the list puts its original in 265 of 271; in the other 6 only a sketch, a work plane,
  a component made, or a second Lip lies between.
- The number in the name can differ from the original's (`Extrude` 2 beside `Extrude` 11).
- Samples, each a step the body's own history blob shows and no listed feature makes:
  `BKHM12_BF12_Risers.f3d`, component 10034 `Nema23 Plate`, extrude 10317 (body record
  10146); `z_carriage_front.f3d`, 159316 `[a]_Z_Carriage_Right`, extrude 159957, the listed
  original 159924 in `Z_Carriage_Right`; `macro keyboard v2.f3z`, 158364 `led cover`, extrude 159835;
  `xy_joints.f3d`, 23582 `[a]_XY_Right`, the derived base feature 23637 and extrude 69993,
  whose original 69899 has a third copy 69946.
- **How many**: 658 components of 164 files have listed features that make or change bodies
  and beside them unlisted ones with a body of theirs: RemoveBody 347 components, BaseFeature
  227, Extrude 54, MoveBody 32 (one file), Fillet 29, Thread 28, DerivedBaseFeature 20, Chamfer 10,
  Hole 9, Move 8, Mirror 7, DeleteFace, Scale, Revolve, OffsetFaces 5 each,
  RectangularPattern, MoveFace, SnapFit 4 each, Split 3, Lip 2, Sweep 1, PCBExtrude 1. Without the
  RemoveBodies and base features, which another feature made: 173 components of 86 files.
- **A copy without effect**: the three bytes in front of the reference to the state object
  `6CCF41D5` are `x 01 00` in 15 copies, and 12 of them name no body where their originals
  do; `x 01 01` in 4, whose originals have the same ("Suppressed and rolled back"). 22
  originals have the second byte while their copy does not.

**The feature list's order and the timeline's are not the same.** The timeline `B65B5682`
lists the same features with their parts. Of 467 designs whose timeline holds items, the
features stand in the timeline in the feature list's order in 325; in 142 they do not (in
35 of them each component's features are one block of the list, in 107 the components
alternate). Taken component by component, the own features are in the same order in both
in 3862 components and in another in 340. Where they differ, the timeline has the entries
that make a component, the work planes and the sketches earlier: `BooleanIntersectContained.f3d`
has the list Sketch1, Extrude1, `54F9ACE8`, Extrude1, Extrude2 and the timeline at the
places 2, 0, 1, 3, 4; also `Bottle Sample - Small.f3d`, `Wallet_Challenge
Exercise_CAD.f3d`. **Open: which of the two is the order the features are computed in.**
The importer takes the list's; a history in the wrong order does not give the stored
solids. A design made on purpose would settle it (`docs/TEST-FILES-WANTED.md`).

#### Designs without a history

**A design either has the objects of a history, one set for each component, or none of
them.** Surveyed on 2026-12-11 over the 2346 designs with an active design segment (class
tables, feature lists, timelines, blobs of each):

| | Designs | What is there |
|---|---|---|
| with a history | 1866 | a feature list `2F4C1849` with entries |
| **without the classes** | **477** (102 files) | the class table of `MetaStream.dat` does not name `2F4C1849`, the timeline `B65B5682`, the owner `C3423E04`, the item list `3A6D1E62`, the state `6CCF41D5`, the occurrence path `549FBB80`, `12D00AC0`, `5D89B935`, `5D15E992`, `016D8C93`, `B13113CC`, the history blob's object `74CA4562`, the body record `D26351F0`, the parameter item `D91D429C`, nor `A2052F46` or any class that derives from it (no feature class at all) |
| the objects, all empty | 2 | one component, no blob, a feature list with count 0 and a timeline of 37 bytes: design 2 of `Ahmedshaikh77__Fusion-360/Robot/Robot Assemble.f3z`, design 0 of `AzelogluLab__Sensor/3D Printable Parts/Optical Path/Optical Path.f3z` |
| an empty feature list, a timeline with items | 1 | below |

- **The 477 hold no history anywhere.** No `.smbh` (475 hold `.smb` only, 2 no blob), no
  timeline, no feature, no record of what made a body. Stream versions 2: 2 (every design of
  that version), 3: 40, 4: 96, 5: 294, 7: 3, 8: 42; 274 have one component, 9807 components
  in all. In the 1869 other designs every one of the first twelve classes is named and
  the owner, the feature list and the timeline have exactly one object for each component:
  the history is of the design, never of some of its components.
- **In the component**: where a component with a history refers to its owner `C3423E04`
  (after the reference to `91461D14` and four zero bytes), these have a null reference; the
  reference to a container `CD57BC48` in front of `91461D14` (the `.smbh`'s, by the look
  of it) and the one to `8D398934` are null too. The component is 30 bytes shorter for the three. Pair of one
  author, same class versions (stream 4, component 15): `M3 8mm Socket head.f3d` (none;
  161 objects) against `M3 8mm FlatHead.f3d` (one base feature; 189 objects), both
  `VzBoT3D__VzBoT-Vz330`. The classes the second has and the first lacks are the twelve
  above and the base feature's own (`D7015B81`, `5FBE538E`, `B7F34D7B`, `493A89BA`,
  `5988EB6C`, `D26351F0`, `074F9459`, `8D398934`); no class is in the first alone. A flag
  that says it in one place (the design's type) was not looked for beyond this pair.
- **By the look of it these are designs made or saved with the history not captured**
  (direct modelling): what they are in Fusion's terms is not proved from the bytes, only
  that nothing of a history is stored. A design of imported geometry *with* a history is
  another thing: its bodies hang on base features ("Base features") and it has all the
  classes.
- **Sketches without features.** 74 of the 477 hold sketch objects `44A64366` (2735, with
  their points, lines, constraints and dimensions `8C780195`; 72 have the root
  `SketchesRoot`), and none a sketch feature `8DA771B7`, an extrude or a profile: a sketch
  is there as an object of its component (its last reference is the container `5275CBA4`,
  whose last is the component), and nothing says a body came from it. 17 hold parameters
  `7A6A3D31`. Sample: `machine-class-week11/x-axis/Endstop Target v1.f3d` (236 objects,
  one body, sketches 195 and 237).
- **Joints as plain objects.** 22 of them hold objects of classes that occur in no design
  with a history: `E8EF7CAB`, `002B4C56` (base `FB4BD8F6`), `5F21AFFB` (bases `B34F345B`,
  `4F3BBA3D`), `D1B70467` (texts `Matrix3dId::Origin`, `Matrix3dId::PrimaryAxis`,
  `Matrix3dId::SecondaryAxis`, `AngleZ`, `OffsetX`, `OffsetY`, `OffsetZ`), `067B105B`,
  `0429A637`, and rarer `657A029E`, `EBE2F056`, `18B6CC55`, `2E76EE31`. They refer to
  bodies `D3937028` and to each other: joints and their origins, by the texts, which a
  design with a history holds as features. Not decoded. Sample: design 13 of
  `enderwire-open/EnderWire-Open-Initial.f3z` (objects 271, 273, 283, 293, 303).
- **The components they are** (`tools/fusion_blockers.py`, "in designs that store no history"):
  5679 placed components with solid bodies, in 222 of the 477 designs, in 84 files (53
  `.f3d` with 4173; 31 `.f3z` with 1506 in 169 member designs, read as any other member).
  Every one is of a design without the classes; none is of a design whose list was missed.
  In 59 files every component with solid bodies is such a one, 25 `.f3z` mix them with
  members that have a history. Ten files hold 70 %: `Voron_2.4r2_Assembly.f3d` 1314,
  `Sideswipe_V3_Fusion360.f3z` 415, `Trident_Assembly.f3d` 410, `Ender SW Release_2.f3d`
  410, `V0.2R1_Master_Assembly.f3d` 384, `Switchwire_Assembly_v1.f3d` 345,
  `RCM_f360_archive.f3z` 195, `VORON_Legacy_Assembly.f3d` 187,
  `Prusawire.2026.R1_Modeled_Belts.f3z` 167, `Jumbo Laser v11.f3d` 166. Of the 5679, 2876
  are of a design without any sketch, 2552 of a design with sketches but own none, and 251
  (36 files) own a sketch; smallest of those `VEX-CAD__VEX-CAD-Fusion-360-Library/Hardware/
  Nuts/8-32 Nuts/Flange Nut (8-32, Nylon).f3d` (182 objects, component 3, one sketch).
  The other 255 designs without the classes give the reader no placed component with
  solid bodies (167 in the same 84 files, 88 in 18 others; why each is not placed was
  not looked at).
- **Ruled out: a history in another segment.** Beside their design segment these designs
  hold `FusionACTSegmentType` (43), `FusionBrowserSegmentType` (29) and animation and
  simulation segments; a history class is named in only four, in
  `SimulationModelAssetSubtype/Design1` (`FusionDesignSegmentType1` in one), a folder
  without blobs. In three it is a design of 186 or 187 objects with no component and no
  body, whose feature list holds one feature `WorkingModel` (class `75F5C375`) and whose
  timeline four items (`V0.2R1_Master_Assembly.f3d`; design 7 of `nxp-cup-2026/Full Kit
  Rev2 Assembly.f3z`; design 1 of `BenMakesEverything__Ben_CNC_v1/Bens_CNC_v1.f3z`). In
  design 91 of `Sideswipe_V3_Fusion360.f3z` it has 405 components and 826 body objects,
  and its feature list 467 `DerivedInstance` `66E375EA` and the `WorkingModel`: the
  simulation's copy of the design's occurrences. Neither is a history of the bodies.
- **An empty feature list with a timeline that holds features**: design 90 of
  `prusawire-2026r1/Prusawire.2026.R1_Modeled_Belts.f3z` (member `77bb8dfb-...f3d`, `Prusa
  Expansion Joint v1`, stream 8, one component, one `.smb` and one `.smbh`). Feature list
  541: `00 00`, the owner 532, count 0. Timeline 534: 65 items, among them a base feature
  (1195), two sketch features, two extrudes, a hole and a thread, with their parameter
  items and selections. The owner's table counts `DcBaseFeatureMetaType` 1,
  `DcJointOriginFeatureMetaType` 24, `DcThreadFeatureMetaType` 1 and no sketch, extrude or
  hole. The one design of the corpus where every feature is in the timeline alone ("Features
  the feature list leaves out" has components of that kind beside listed ones); the root
  of its file does not place it. Read alone (the member as a `.f3d`), its component has
  the timeline's features and is refused by them: `feature-kind: Thread`, and behind it
  `profile-curve` and `hole-position: point of another kind`.
- **A component without a history in a design that has one**: two in the corpus, `XY
  Frame` (799456, two bodies) and `Y Axis (3)` (873616, one) of
  `PrintNC-V4__Design/V3-Legacy/CAD/PrintNC-V3.0.f3d`. Each has its owner, item list,
  feature list (36 bytes, count 0) and timeline (37 bytes, no item) as every component
  of the design; no feature names its item list. Its `.smbh` object lists no body and
  names no file; its `.smb` lists the bodies, which carry the tag `BASEFEAT_PM_BODY_REF`
  as a base feature's own bodies do, and no base feature and no body record `D26351F0`
  names them: only their container `CD57BC48` and object 487 (class `A2EDAFD4`) do. By
  the look of it bodies of a base feature that is gone; not proved, so the reader says
  `no-features: of the component` of them, not `base-features-only`.

#### Entries that make no geometry

No body record `D26351F0` names them (every fourth file: `54F9ACE8` 10302 of 10302,
Position snapshot 325, WorkPlane 598, timeline group 215, WorkPoint 11, WorkAxis 6). A
fillet has none either, so that alone proves nothing: the proof is the components whose
other features, built without these entries, give exactly the stored solids (counts
below, from the importer's check on the designs that hold such a component of sketches,
extrudes, fillets and chamfers).

- **Component made or placed** `54F9ACE8`: stands in the item list of the **parent**: the
  occurrences its creation items name ("The timeline") have that component as parent in
  20538 of 20613. It makes an occurrence and no body; the features that then fill the new
  component stand in the new component's item list. A parent whose history holds one
  gives its stored solids in 8 components of 8 designs (the root of seven
  `BooleanIntersect*.f3d` and `BooleanExactOverlap.f3d` of the Gallery test data,
  `bottom bit` of `single chanel puller (rubber band).f3d`), and differs in none.
- **Position snapshot** `8EE00B00` (s16 `Position`): in the item list of the component
  whose occurrences were moved. Not decoded (it would hold placements). Confirmed on
  2 components built without it: the root of `Concept Car CAD Project.f3d` and
  `Y axis idle  bracket` of `New assembly.f3z`.
- **Canvas** `0EE4A83E`: a picture on a plane, in the item list of its component; no
  body record names one. Confirmed on the 31 boards of PCB designs that hold one
  beside sketches and extrudes: built without it, each board is exactly its stored
  solid in SolidCraft.
- **Mesh features**: base mesh feature `99F6967E` and its older form `6050B41C`, Scale of a mesh `548B7CBE`, Modify
  `DDB7BC00`, MeshReduce `BE693D4C`, MeshRepair `68691143`, GenerateFaceGroups `CA2AE956`
  and CopyPasteMeshes `82824A10` ("Mesh bodies"): within two references of each (143
  objects in the files up to 80 MB, CopyPasteMeshes up to 25) stands a mesh body, and of 142
  no solid. The base mesh feature is confirmed on 2
  components built without it: that of `MGN12_rail_guide_x2.f3d` and the one of
  `RightLeg` (2 bodies). The others are not confirmed on a stored solid: the one component
  whose history is read beside a Scale and a Modify, the root of `OneRing_v2.f3d`, differs by
  0.18 mm² of 1353 (6 faces, stored 10) by an engraving whose feature the file no longer
  has (docs/fusion/REFUSALS.md), not by a mesh feature. **Convert Mesh** `62B85DC3` is
  none of them: it makes a solid ("Mesh bodies").
- **JointOrigin** `02E8AA49`: a place for a joint, in the item list of its component. No
  body record names one (0 of 7808 objects in 111 files). It refers to `5662F619`, to
  the selections of a hole's point and plane `69EE2FA7` / `F2A7590D`, a placement
  `7B6C3C2D`, `9716F783`, and joints `8DFDD543` refer to it; it refers to no body. Not
  decoded further. Confirmed on 9 components of 7 files that hold one beside features
  that are read: built without it, each is exactly its stored solid (`Component` of
  `paulsamuel-w-e__Fusion-360-Projects/Slider Joint Trial.f3d`, 174 KB; `knee` of
  `BiomecanichalLegProsthesisPrototype.f3d`; `Board` of
  `Air_Quality_Sensor_Assembly.f3z`). 12 more such components differ from their stored
  solids; the one looked at (the other `Component` of `Slider Joint Trial.f3d`) is a body
  moved in from another component ("ComponentFromBodies"), the others were not looked at.
- **ExternalDerived** `8ACBA2E5` and **`428956BD`** (`DerivedContext`): the Derive
  features of "Derived base features". No body record names one (81 and 13 objects):
  the bodies are those of the derived base features they made. Not confirmed on a
  stored solid with a history: the components that hold one are of derived base features
  only, or refused for another reason.
- **Timeline group**: above. It is no feature: its members are in the list on their
  own. Confirmed on 2 components: the root of `Concept Car CAD Project.f3d` (4 groups) and
  that of `Challenge_Digital Caliper Insert.f3d`.
- **The class tree tells what a feature works on.** Surveyed on 689 files (every class of
  an object in a feature list or timeline, its chain of base GUIDs, no exception): features
  that change bodies derive from `666BFBBC` (base `A2052F46`: Fillet, Chamfer, Thread,
  Draft, Scale, OffsetFaces, MoveFace, Move `64E40C8E` and its child Align `359F7902`), and
  those that can make a body from its child `2EDC2536` (Extrude, Revolve, Hole, BaseFeature,
  Combine, the patterns, Mirror, Shell, ...). Features that work on **occurrences** derive from
  `BADF6309` (base `A2052F46`), in four groups:
  - through `54F9ACE8` those that make or place one: PasteInstance `D57B1A22`, the component
    inserted from another design `428B5C6E` (its child `2931E994`: the fasteners, `Screw`,
    `Nut`), DerivedInstance `66E375EA`, `8DBAF917` (no name; 11 files, all of PCB designs);
  - directly: Position snapshot, RemoveInstance `D3DC9613`, Ground `21E03EC1` (also named
    `Pin`, `Unpin`), MotionLink `29098FE8`, Arrange `8ADB24F3`;
  - through `9DD3D1F9` Joint `8DFDD543` and As-built joint `AA8B3D40` (in some streams with
    `1DD16F52` between, which GeometricRelationship `D0F69AAA` derives from too);
  - through `8DC49A8A` the component patterns: `E8816367` rectangular, `85B1FC69` circular,
    `EBCDE6CC` along a path.

  **The one exception is `F02B9CA0`** (base `BADF6309`): ComponentFromBodies `56225BC7` and
  PasteBodies `BA3059E4`, which do move bodies. MirrorComponent `71BBEDD5` stands under
  `046D6232` with the Derive features `8ACBA2E5` and `428956BD`. Directly under `A2052F46`:
  Sketch, CreateComponent `78B9DEFC`, JointOrigin, Canvas, Decal `1339A425`, PCB, RemoveBody
  `4A782808`, `5E594D2A`, `827B3935`, `89FB64C8`: there the tree says nothing.
- **Joint, As-built joint, Ground, MotionLink, GeometricRelationship**: no body record names
  one (3422, 912, 282, 28 and 15 objects in 111, 138, 78, 11 and 3 files). What they select
  are occurrences: through `7F5A0426` / `2E3AC990` to occurrence paths `549FBB80` (3422 of
  3422 joints, 912 of 912 as-built joints, 281 of 282 grounds, 28 of 28 motion links). 59
  joints and 77 as-built joints also reach a body record, by the face or edge a joint was
  set on: they name it, they do not change it. Each ends with the item list of the component
  it was made in, usually the root, and its occurrences may be of other components. The
  positions they gave are in the occurrences' placements. Joint kinds, limits and offsets are
  not decoded.
- **PasteInstance** `D57B1A22` (1479 in 107 files: `CopyPaste` 879, `CutPaste` 594), **insert**
  `428B5C6E` (1723/84), **DerivedInstance** `66E375EA` (841/39), fastener `2931E994` (21/4),
  `8DBAF917` (208/11): like `54F9ACE8` they stand in the item list of the **parent** their
  creation items place the occurrence in (1206 of 1295, 1170 of 1213, 1065 of 1087, 21 of 21,
  208 of 208), and no body record names one. A copy is another occurrence of the same
  component, a `CutPaste` moves the occurrence and names the RemoveInstance that took it from
  its old place. Neither touches the bodies of the parent; those of the component placed are
  made by the features of its own item list (a DerivedInstance's are derived base features).
- **RemoveInstance** `D3DC9613` (929/65, 338 of them in a feature list): takes an occurrence
  away ("The timeline"); the component keeps its bodies. No body record names one.
- **CreateComponent** `78B9DEFC` (10335 in 357 files, never in a feature list, always in a
  timeline): the empty component itself. Where its occurrence's maker is found it stands in
  the same list as that one, the parent's (8717 of 8717), not in the new component's. No body
  record names one. It is **not** ComponentFromBodies.
- **Component patterns** (`E8816367` 77/11, `85B1FC69` 22/8, `EBCDE6CC` 3/1) and
  **MirrorComponent** `71BBEDD5` (151/38). A pattern stands in the item list of the parent its
  copies are placed in (613 of 646 and 80 of 84 creation items of the first two); the copies are
  further occurrences of the same component. No creation item names a MirrorComponent (0 of
  151); the component it made holds a derived base feature in its own item list ("Features
  the feature list leaves out"). No body record names any of them.
- **PathPattern** `B0B3D9E5`, of bodies along a path (`EBCDE6CC` is the one of components): not read.
  `UAV_V1.f3d` 6084 makes three copies of a blade of 7140.39 mm³, turned with the path; `Six Axial
  Cobot.f3d` has two in `Jaw 4`, one in `Jaw 7.1` and four in its main component. SolidCraft has
  `solid.pattern.path`; not tried on them.
- **Decal** `1339A425` (83/15): a picture on a face. It reaches the record of the body it lies on
  (83 of 83) and no body record names it as maker.
- **Convert to Sheet Metal** `ACE707B5` (`ConvertToSheetMetal`; 15 in 4 files, class version 0):
  no body record names it as maker (0 of the 213 in its four designs). From offset 19: `00`, a
  byte F as an extrude's, references to two holders `2CA5A1CD` and one `69EE2FA7`, u32 1 and the
  first holder again, a GUID. Each holder selects by a recipe with a face copy `C46D3EEB`; what
  each picks was not looked at. Bends and flanges (`1CF7B9E3`, `7AFA0A65`) that
  follow one are features of their own. Samples: `Ender 3 Fully Jointed.f3d` (12, no feature
  after the last of them), `Main.f3z` 3219, `FlangeCutter.f3z` 173070,
  `Prusawire.2026.R1_Modeled_Belts` 7806.
- **Align** `359F7902` (63/20) changes bodies: it derives from Move and reaches a body selection
  `9716F783` and body records in 63 of 63 ("Align"). It is not one of these entries. **Arrange**
  `8ADB24F3` (19 files) changes no body: it lays occurrences out on a sheet (its text names
  `MSFNestArrangeAlgorithm`). Its holders each keep a selection `5662F619` with two occurrence paths
  `2E3AC990`, one more a plane `5A1BF548`; none keeps a body selection `9716F783`, and no body
  record of the 19 files names an Arrange. The components it makes ("Arrange1", "Envelope1(Qty: 1)") hold no
  body. In `3D Label.f3d` it is the last step (18), and the eight bodies the file
  keeps of its component are those of step 17, in the same place.
- No entry of the feature lists is named "Rigid Group": the class of one is not known.
- **Confirmed on stored solids**: components that list such an entry beside features that are
  read, built in SolidCraft without it, are exactly their stored solids, and stand in the opened
  design where the file places them. From the check on 24 files; components per kind:
  As-built joint 11, Joint 6, CreateComponent 6, PasteInstance 5, rectangular component
  pattern 4, insert 3, RemoveInstance 2, Ground 1, DerivedInstance 1, MirrorComponent 1,
  fastener 1, Decal 1. Samples: the root of `Concept Car CAD Project.f3d` (1.2 MB: 6 joints, 2
  as-built, 2 paste, a pattern, 2 removes), `Suspension Linkage v16` of `Motorcycle Suspension
  Linkage.f3d` (1.5 MB: joint, as-built, paste, DerivedInstance, MirrorComponent),
  `Challenge_Digital Caliper Insert.f3d` (Ground), `Y axis idle  bracket` of `New assembly.f3z`
  (3 fasteners, an insert), `SWITCH_SPDT_PTH_11.6X4.0MM_LOCK` of
  `Air_Quality_Sensor_Assembly.f3z` (CreateComponent), `Pololu 5V Boost v3` there (Decal).
  **Not confirmed so** (passed over by their class and what they select alone): MotionLink,
  GeometricRelationship, the circular and the path pattern, `8DBAF917`.
  Four components freed by passing an entry over differ from their stored solids, so they stay
  exact solids; why was not found: `Battery` of `Micro Class Drone.f3d` (volume; a Decal, and its
  body was moved in from another component, where a later feature may have changed it),
  `WasteBoard` of `PrintNC-V3.0.f3d` (volume; a Decal, two extrudes), `push button swich (1)` of
  `macro keyboard v2.f3z` (two bodies for one; an extrude to a face), the root of
  `butane torch v2.f3z` (volume and area right, the place not; a sketch, an extrude, a work
  plane, a position snapshot).
- **WorkPlane** `D869265F`, **WorkAxis** `803DEC43`, **WorkPoint** `5F40832C`: in the item
  list of the component they are made in. A work plane ends with: a reference to an origin
  plane `8D424E29` or what else it hangs on, its placement `7B6C3C2D`, its parameter item
  (role `AlongDistance` for an offset), selections, states, the item list. Not decoded
  further. A component with one gives its stored solids in 3 (`Tool-Dowel-Fixture v6`
  of `Tool_Dowel_Fixture-Parametric.f3d`, a plane no sketch is on; `PCB Mockup` of
  `out/fusion-extracted/969beca85332e0dacdc5/1.f3d`; `heated_bed v2` of
  `b697c35e3c816fd2ad83/21.f3d`, three work points).
- **A sketch on a work plane**: the sketch feature's plane selection `5A1BF548` has a state
  object `6CCF41D5` that names the work plane (and the frame leads to it, "Sketches").
  The sketch stands on its frame `F47A46FB` as every other (`PCB Mockup`; `rods` of
  `out/fusion-extracted/a22626ee7939214cd23e/2.f3d`, work plane 336, sketch feature 364).

#### A feature's message

A feature refers to an object `5FBE538E`, and so do some of its selections, a sketch and a
joint: what Fusion had to say when it last computed it (the mark on the feature in the
timeline).

- **`5FBE538E`**: after the header `00`, u32 1, `00`; u32 n; n references to messages
  `1ABFB679`; with n > 0 a u32, **the level**. n is 0 on nearly every one; 2 and 3 are seen
  (`OWNER_OCCURRENCE_LOST` with `TARGET_OCCURRENCE_LOST`, 20 times).
- **`1ABFB679`** holds the message's name as ASCII text (`EDGE_REFERENCE_LOST`).
- **Level 3 is an error, 2 a warning.** By name, 684 files up to 30 MB: level 3
  `TARGET_OCCURRENCE_LOST` 399, `PROJECT_SOURCE_LOST` 370, `SKETCH_REFPLANE_LOST` 184,
  `BODY_REFERENCE_LOST` 171, `ENTITY_REFERENCE_LOST_USE_CACHE` 169, `EDGE_REFERENCE_LOST` 90,
  `TARGET_BODY_REFERENCE_LOST` 56, `PROFILE_REFERENCE_LOST` 48, `FACE_REFERENCE_LOST` 37,
  `TOOL_BODY_REFERENCE_LOST` 35, `FILLET_NO_EDGE_FOUND` 15, `DRVECTOR_COMPUTE_FAILED` 10,
  `ALL_TOOL_BODY_REFERENCE_LOST` 9, `NO_TARGET_BODY` 5, `CHAMFER_NO_EDGE_FOUND` 2; level 2
  `SNAPSHOT_NOTHING_CHANGE` 93, `TARGET_OCCURRENCE_LOST` 72, `NO_TARGET_BODY` 26,
  `VCS_SKETCH_SOLVING_FAILED` 10, `RIGID_GROUP_OPERAND_LOST` 9, `OWNER_OCCURRENCE_LOST` 8,
  `JOINT_LOST_ORIGIN` 7, `TOOLBODY_CREATION_FAIL_WARNING` 5. So the level is not the name's:
  two names stand at both.
- **A feature with a message of level 3 changed nothing.** `ElbowBracket.f3d`: its `Fillet4`
  has one; without it SolidCraft builds exactly the stored solid, with it the fillet does not
  fit. One file only; no other case of the corpus is decided by it (the rest of their
  components is refused for something else).
- **A Mirror or a pattern carries its message on its result map** `8DB90DAE` ("Mirror"), not on
  itself, when what it repeats is gone from the design: `ENTITY_REFERENCE_LOST`, level 3, and
  the object it names is not in the design's list. It changed nothing. Five of the 751
  Mirrors and patterns of the corpus's files up to 40 MB: `Chip -- Editable.f3z` design `c9383f3c…`, the
  rectangular pattern 3327 (of the feature 3281 and the body 264, both gone): without it the history gives exactly the
  stored solids; the circular ones `end effector.f3d` 201031, `Iteration 1.f3z` 125705,
  `ROBOTIC ARM.f3z` 77288 and `MGB_3.f3z` 265039 (this one has `…PATTERN_SOURCE_LOST_FACESET`
  on itself too) are not judged by a stored solid.
- **A fillet can have changed nothing without a message.** `IC4 Mount` of `bike mount v4.f3d`:
  Fillet4 (object 8787, operation 388) has no step, no stored face carries its operation (387,
  389 and 390 are there), and Fillet5 and Fillet6 round the same edges again. Its message object
  is empty, its two bytes in front of the state are `00 00` as those of Fillet5 and Fillet6. One
  case; how the file marks it is not found.
- **A message on a selection does not say so of the feature.** `LeMond Promaster.f3d`,
  `Peloton.f3d` and `Life Fitness IC7.f3d`: the tool of a Combine has
  `ENTITY_REFERENCE_LOST_USE_CACHE`, and the fillet behind the Combine rounds an edge that is
  only there when the Combine was done: Fusion took the copy it had kept ("Combine").
- Not read: 14 entries on objects `C2CEDAE7` with attributes in front and texts such as
  `IsLegacyStatus`.

#### Base features

7364 objects `D7015B81` in 2346 designs (class version 4: 6978, version 3: 375). Read:
which bodies one owns. Not read: the rest of the object.

- **The object** (design 46 of `out/fusion-extracted/9edd175c9209f8c6817a`, object 217,
  504 bytes, class version 4; `cover-empty v2.f3d`, object 190, 348 bytes): header; `01`;
  u32 2 and two references, **the two body objects of its body** (their order differs from
  file to file); u32 1, `00`; `01 00 00 00` and two s16 GUID texts (the second is a GUID
  text of the second body's object) or zeros in their place; **a list (u32 n, references)
  of body objects**; a reference to an object `493A89BA` ("A sketch drawn inside a base feature"); **a list (u32 n,
  references) of body records `D26351F0`**; an s16 GUID; a second reference to the
  `493A89BA`; the name ("Base Feature") and the common end of a feature.
- **A derived base feature `B1E5B971` without a body record** lists its body objects itself:
  after the header `00 00 00`, a list (u32 n, references) of them, the ones its component
  stores (`SmartBike2k Assembly v5.f3z`, object 182 with bodies 282, 296, 310;
  `Prusawire.2026.R1_Modeled_Belts.f3z`, object 9128 with 9141).
- **A trap of the body record**: its second flag, 1, stands in front of the reference to its
  body, so a scan for references reads `01 01 dd 00 ...` as object 56577 (`dd 01`) where the
  design has one, and misses body 221 (`BKHM15_BF15_Risers_and_Stepper_Plates.f3d`, record
  281; 23 components of 8 files). The record has to be read by its layout.
- **A sketch drawn inside a base feature** is a sketch object `44A64366` that no sketch
  feature `8DA771B7` names; it is in no feature list and has no name.
  - **Which base feature**: the sketch and the base feature refer to the same `493A89BA`. Of
    the corpus's sketches without a feature 1699 have one that exactly one base feature
    refers to, 131 one that none refers to, 2744 have none at all; 11350 sketches with a
    feature have none, 2 have both.
  - **Or which DerivedBaseFeature** `B1E5B971`, in the same way: a sketch brought from another
    design. In 539 designs (`.f3d` up to 12 MB) 71 sketches without a feature have a
    `493A89BA` that exactly one `B1E5B971` refers to, 264 one of exactly one base feature
    `D7015B81`, 6 one that neither refers to, and none one that both do. Proved by built
    histories equal to their stored solids: the boards of `Eagle tutorial video v5.f3d` and
    `Game Controller PCB v7.f3d` ("PCBExtrude and PCBHole").
  - **Its plane** is its frame `F47A46FB` (it has no placement `7B6C3C2D`; every sketch of
    the corpus has a frame, four have two).
  - The base feature stands in front of the extrude that uses the sketch in the feature list
    wherever one is found.
  - **The direction in such an extrude's header** is the frame's normal in 125 extrudes, never
    its opposite; across it in 28 and oblique in 3, with nothing in the sketch that explains
    it. Such an extrude ran **along the frame's normal** all the same. Proved by built
    histories equal to their stored solids: `RCM_Left_Panel v1`, `RCM_Front Panel v2` and
    `RCM_Front Panel PS` of `RCM_f360_archive.f3z`. By volume: extrude 277 of `1.000 Standoff`, header (1, 0, 0), normal (0, 1, 0): along the
    normal the solid has 536.372196 mm³, the stored one 536.372198, with the same box and
    centre of mass (its area differs, 933.9081 against 933.9597 mm²: not explained, so the
    component stays its solid). Open: what that direction means.
  - Samples (`github/VEX-CAD__VEX-CAD-Fusion-360-Library`): `1.750 Torx (Star) Screw (8-32,
    Steel).f3d`, base feature 215, `493A89BA` 219, sketch 225, frame 226, extrude 249 (pieces
    389); `1.000 Standoff`, base feature 253, `493A89BA` 257, sketch 165, extrudes 277, 343,
    376. `SUN GEAR 2.6`, base feature 677, sketch 683, extrude 547.
- **A base feature holds each of its bodies twice**, as two body objects `D3937028` that
  refer to each other and are told apart by a tag text in the body object (after a head of
  0x14 bytes: `01`, u32 1, s8 the tag, s8 `PassiveRefMetaType`, the reference to the other
  body; a body of no base feature has the tag `null`):
  - the **timeline's body**, tag `BASEFEAT_DM_BODY_REF` (the tag names what the body
    refers to): listed by the component's `.smbh`. It is the body the later features go on
    with; the base feature's body record (s8 GUID, a reference to the body, a reference
    to the feature) names it.
  - the **base feature's own body**, tag `BASEFEAT_PM_BODY_REF`: listed by the
    component's `.smb`, and by the base feature's list of body objects.
  Counts over the corpus (bodies by tag and the blob that lists them):
  `BASEFEAT_PM_BODY_REF` in a `.smb` 33084; `BASEFEAT_DM_BODY_REF` in a `.smbh` 31928, in
  a `.smb` 5370, in no list 28; `null` in a `.smb` 23760, in a `.smbh` 15123;
  `FORMFEAT_DM_SUBD_REF` 57 (a Form's body: "Form"). Base features by what
  they hold: one body (one `.smbh` body, one `.smb` body, one record) 5960; several 850;
  two 299; none (an empty base feature: it may hold sketches or surfaces only) 244.
- **A base feature edited again keeps its former bodies**: its list of body objects then holds
  more own bodies than it has records, and the former ones name no timeline's body. In the 525
  `.f3d` below 6 MB the two are as many in 947 base features and differ in 7:
  `Adafruit PyGamer.f3d` 13535 (10 own bodies, 6 records), 14440 (2, 1), 14481 (7, 6), 14619
  (2, 1) and `PrintNC_Logo.f3d` 11293, 19086, 20629; in all 7 the bodies that name one are as
  many as the records. The components of PyGamer rebuild exactly from those alone.
- **Designs by their timeline** (designs of one component with one non-empty feature
  list that holds a base feature: 561; 440 more have several components): (a) **base
  features only: 352**; (b) base features and then only sketches, extrudes, fillets and
  chamfers: 74 (in 60 every stored body is a base feature's; in 14 the base feature is
  empty and the later features make the body); (c) other kinds follow: 135.
  `tools/fusion_history.py FILE --base-features` prints a design's.
- **In all 352 designs of (a) the component's `.smbh` lists exactly the timeline's bodies
  of its base features (the bodies its body records name), and its `.smb` exactly their
  own bodies.** So there the stored solids are the base features' bodies, and the design
  has nothing else to import as history.
- **The `.smb` keeps a base feature's body as the base feature made it; the `.smbh` has
  it as the later features left it.** With only sketches after the base feature the two
  are the same solid (8 of 8 measured: designs 17, 27, 32, 36, 42, 43, 45, 50 of
  `out/fusion-extracted/f1383585176be2460211`); with features that change the body they
  differ by what those features do: `cover-empty v2.f3d` (base, extrude, fillet): `.smb`
  box z 0 to 5.0 mm with 97 faces, `.smbh` z 0 to 5.4 with 121; `0.500 Hex Screw (8-32,
  Steel).f3d`: 73.141 against 244.197 mm³; design 23 of
  `out/fusion-extracted/641992bb91ff0366c027`: z 0 to 360 against 0 to 415; design 49 of
  `out/fusion-extracted/cf946d50375d1a5db81a` (base, fillet): 2309.071 against 2301.730 mm³.
- **A base feature's own body is one of the last records at the top of the `.smb`, by
  its key.** The `.smb` of a component with later features holds more than its list has
  keys: tool bodies of the later features (the piece an extrude joins: z 5.0 to 5.4 in
  `cover-empty v2.f3d`; cylinders of three faces), lone `face` records (sketch profiles,
  the faces a feature names) and bodies below the top (`cover-empty v2.f3d`: `body` 21,
  which a `lump` refers to). What tells them apart:
  - **The third number of the blob's header counts the records at the top**: the header
    record 0 and the records nothing in the blob refers to, which come first (4 in
    `cover-empty v2.f3d`: `body` 1, `face` 2, `body` 3).
  - **The blob object `40DCC3F4` refers to an object `E55D0457` that counts the records at
    the top that are not the listed bodies.** After its header of 15 bytes: `00 00`; u32
    0; u32 n; n u64 (values like addresses, others in every file: not read); u64 a counter
    (one more than the highest id that follows); `00 00`; u32 n; n u64 ids, falling; the
    object ends there. `cover-empty v2.f3d`: n 2, ids 1, 0, counter 2; `0.500 Hex Screw
    (8-32, Steel).f3d`: n 3, ids 0x1c9d, 0x1c9c, 0x1c89, counter 0x1c9e;
    `Printed_Mount_Spacer.f3d` (an empty base feature, no key): n 3, ids 0x10, 0xf, 0xe;
    `arm.f3d` of `itsebuka__3-DOF-Robotic-Arm`: n 20, ids 0x4c down to 0x39. **An id is the
    number of a selection's copy**, and the record at its place, #1 to #n, keeps what was
    picked ("A face picked for a fillet or a chamfer").
  - **Records at the top = 1 + n + the keys of the list, and the body with the key k is
    the record n + 1 + k**: the n records the later features keep come first, the base
    features' own bodies last, in the order of their keys. Measured on the `.smb` of every
    component with a `.smbh` in the 153 files whose timeline has a base feature beside
    other features (blobs to 4 MB): the count holds in 7869 of 7869 blobs. The record
    against the `.smbh` body the body object refers to (the box of the vertices and their
    number): the same and no other record at the top the same 7077 (3275 of them in a blob
    of several keys, 747 with one key and n > 0), the same and another record too 2485,
    another one and no record the same 5946 (bodies the later features changed or moved),
    another one and one of the n first records the same 130, another one and the record of
    another key the same 2 (`Micro Class Drone.f3d` of
    `Part-model-for-3D-printing-resources`, blob object 25858, 8 keys, n 491: the keys 0
    and 1 against 3 and 2; alike bodies that a Move follows are not ruled out).
    So the examples: `cover-empty v2.f3d` record 3 (n 2), the hex screw record 4 of 4 (n
    3), design 46 of `out/fusion-extracted/a26a26d5165a618d0db8` the last of five bodies
    at the top (identifiers 0, 1, 2, 3 and -1, one key).
  - Looked at and no rule: counting the keys from the end of all `body` records (bodies
    below the top are counted in: design 8 of `out/fusion-extracted/f1383585176be2460211`
    has bodies at 10 and 62 with 11 records at the top); the box of the body object
    against the vertices read (no check of a body's place: "Bodies"); GUID texts (the blob
    holds none that a design object has: 0 in both blobs of `cover-empty v2.f3d`). The
    records carry `ATTRIB_CUSTOM` attributes named `generic_tag_attrib_def` (248 in that
    `.smb`) and `sketch_attrib_def` (48); a `.smb` body has none and the identifier -1,
    the `.smbh` body of the same file a `Timestamp_attrib_def` and a
    `generic_tag_attrib_def`.
  - Not looked at: whether the `.smbh` holds the same state among its earlier states
    ("The history behind the model", section 2, says how they are read).
  Files made on purpose would confirm it by known volumes: `docs/TEST-FILES-WANTED.md`.
- **An empty base feature** (no body object, no body record; its component's `.smb` list
  has no key for it) makes no solid: `Printed_Mount_Spacer.f3d` and `Spacer.f3d` of
  `railcore__parts` (base feature, sketch, extrude) give exactly their stored solid from
  the sketch and the extrude alone.
- **Components by case**, of the 153 files: those whose listed features hold a base
  feature beside other features, 1015 (features only the timeline holds not counted). All
  have at most one base feature that holds a body. With only sketches, extrudes, fillets,
  chamfers, holes and Combines beside it 91: the base features all empty 17; one base
  feature first whose body the later features change 64 (`0.500 Hex Screw (8-32,
  Steel).f3d`, `cover-empty v2.f3d`), first and unchanged 6 (`Assembly_2.f3z` of
  `makerspet__oomwoo-cad`), not first and changed 2 (`LeMond Promaster.f3d`,
  `Peloton.f3d` of SmartSpin2k), not compared 2. With other kinds too 924: empty 65,
  first and changed 708, first and unchanged 97, not first 4, not compared 50.
- **Sketches and profiles behind a base feature** that the history reader does not find,
  in the components above: an extrude whose profile's sketch is no sketch feature before
  it in the timeline (`0.500 Hex Screw (8-32, Steel).f3d` extrude 249, sketch 225;
  `arm.f3d` extrude 295, sketch 560: not looked at where that sketch stands), and an
  extrude whose profile is faces of the base feature's body (`cover-empty v2.f3d` extrude
  210).

#### Derived base features

2175 objects `B1E5B971` (base class `D7015B81`) in 126 designs of 70 files; class
version 10: 1449, 8: 464, 2: 129, 9: 107, 3: 24, 7: 2. 69 stand in a feature list, 2106
only in a timeline ("Features the feature list leaves out"). Read: its body objects and
its maker. Not read: the entries of what it copies, the rest.

- **The object is a base feature's with a block put in** (`VoronDesign__Voron-Trident/
  CAD/native_assemblies/deck_wire_covers.f3d`, object 18572, 686 bytes, class version 10):
  header (19 bytes); **a byte, 1 with bodies, 0 with none**; with bodies u32 n and n
  times (a reference to a body object, u32 0): **first each body's own object, then each
  body's timeline object** (n 2: 18593 own, 18603 timeline; `jakkra__Mars-Rover/CAD/
  Rover_Full.f3d`, object 106185: n 14, seven own, then seven of the timeline); u32 1,
  `00`; **a reference to its maker**, or `00` for none; then the entries of what is
  copied (below); two s16 GUID texts; `00 01 01 00 00 00`; and from there as in a base
  feature: the list of its own body objects, the reference to its `493A89BA`, the list of
  its body records, an s16 GUID, the second reference to the `493A89BA`, the name
  (`Derived Base Feature`), the common end. An empty one (168: `z_mounts_front.f3d` of the
  same folder, object 58596, 366 bytes) has the byte 0, u32 1, `00` and the maker at 25.
- **The entries of what is copied.** Class version 8 (`Rover_Full.f3d`, object 106185):
  u32 n and n pairs of references, **(the source body, the own timeline body)**: 935 →
  106263, 939 → 106269, ... Versions 9 and 10 (`deck_wire_covers.f3d`): u32 1, `00`, u32
  4 and four s8 texts, what is taken over (`Appearance`, `Geometry`, `PhysicalMaterial`,
  `Properties`; 21 objects have `Transform` as a fifth), `00 00 00`, then the pair: the
  source body 333, a body of another component of the design, and the own timeline body
  18603; after 28 zero bytes u32 n and pairs of other things the copy has of its own:
  origin planes `8D424E29` (5061 → 18601), threads `584D9526` with their `52745411`.
  Several bodies have an entry each, with the texts again. Not decoded further.
- **A source in another design** is a reference with that design's key ("References"):
  `nitsuboy__hitbox-controller/f3z/hitbox_shell.f3z`, design `...8dfee862b25.f3d`, object
  215: after the texts `01`, a reference to the feature itself, one to an object
  `ABC8C0E3`, then object 377 (class `5988EB6C`) of the design with the key
  16374382512367729549, then the own timeline body 271. Object 224 of the same design
  has the source as id 2647, the same key and the class GUID text of a body object
  (`D3937028-C20C-4E65-B010-94AD418A5C20`): a body of that design by its id.
- **The maker**, by components that hold derived base features (1327 in 70 files):
  - **MirrorComponent `71BBEDD5`** 1022 / 43 (`deck_wire_covers.f3d`, component 18517:
    maker 18500, which stands in the item list of the parent, refers to the mirrored
    component `E03784ED` 17726, to a DerivedInstance `66E375EA` 18581 and to a plane
    selection `5A1BF548`, and names `Appearance`, `Geometry`, `PhysicalMaterial`,
    `Properties`, `Transform`). The source bodies are bodies of another component of the
    same design; in 57 components of 11 `.f3z` they are objects of another design of the
    archive (`makerspet__oomwoo-cad/designs/one/fusion360/old/Top_Assembly_081426a.f3z`,
    design `...1624e3f7.f3d`, component 1004).
  - **No maker** 212 / 40: the reference is `00` and zero bytes stand where the entries
    are (`Pen Body External Detail.f3d` of `autodesk-learn-cam-turning-projects-custom-
    pen-cam-turning-pen-main-body`, object 242, 555 bytes, class version 8, listed: the
    file refers to no other design, and the root owner's table of kinds has a
    `DcExternalDerivedFeatureMetaType`; `danielzhang122__quadruped-robot/cad/
    quadruped-v1-urdf-source.f3d`, object 6473, version 10). What the bodies were derived
    from is not in the record.
  - **ExternalDerived `8ACBA2E5`** 84 / 11 (s16 name `ExternalDerived`): a feature in an
    item list, for 837 of the 885 objects it made that of the component the derived base
    features are in (`hitbox_shell.f3z` above: 201 in the root component, listed, with
    the seven derived base features 215, 224, ... only in the timeline;
    `umi_pen_end_effector.f3z` of `whiteboard_drawing_hardware`, design
    `...ca7c60ea.f3d`). The sources are bodies of another design of the archive.
  - **`428956BD`** (s16 name `DerivedContext`) 9 / 2: `Icyconfusion__T1-toolchanger-3d-
    printer/New assembly.f3z`, design `...1b918bb6.f3d`, object 205 in the root's item
    list, which refers to the root component (object 3) of two other designs by their
    keys and to its derived base features 224 and 415 (source: object 185, class
    `1787C882`, of another design; `Transform` among its texts).
  No body record names a MirrorComponent, an ExternalDerived or a `428956BD` (163, 81 and
  13 objects): the bodies are the derived base features'.
- **The component stores its own copy, as a base feature does**: each body twice, the own
  object with the tag `BASEFEAT_PM_BODY_REF` in the component's `.smb` and the timeline's
  with `BASEFEAT_DM_BODY_REF` in its `.smbh`, one body record (pair `00 01`) that names
  the timeline's body and the feature (`Pen Body External Detail.f3d`: own 259, key 0 of
  the `.smb`; timeline 379, key 0 of the `.smbh`; record 384). By object: one body 1760,
  several 243, none 168, the own object alone 4. Not measured: the `.smb` record against
  the `.smbh` body (as for base features, "Base features"), and a mirrored copy against
  its source (whether the stored body is the mirrored one, or the occurrence's placement
  mirrors it).
- **What stands with it in its component**, in the timeline's order (the entries that
  make no geometry left out; D: one or more derived base features): D alone 881 / 41; D,
  then DerivedInstance `66E375EA` (occurrences of children) 139 / 21; D, JointOrigin 126
  / 18; D, Move 14 / 4 (`Spur Gear - Challenge.f3d` of `Design-a-mechanical-assembly-
  resources`, the root); D, Thread 12 / 6; D, RemoveBody 10 / 9; CreateComponent
  `78B9DEFC`, D 6 / 5; D with RectangularPattern and Fillet 6 / 6; the rest (about 130)
  with joints, PasteInstance, Split, sketches and other kinds. 1307 components hold one
  derived base feature, 10 two, 7 four; one root holds 810 (`ESP32 Time Server
  enclosure.f3z`).

#### Form

`6C90740C` is the Form feature (its name text is `Form`): the feature that holds a body
modelled as a T-spline. 38 Forms in the 28 files up to 20 MB that hold one (class version
4 in stream version 4: 20; version 5 in streams 5 and 8: 18); the larger files were not
looked at. `SAMPLES` below is `github/tertiarycourses__TGS-2021005540-Product-Design-with-Fusion-360/labs`.

- **The object** (`SAMPLES/Lab-05-build-a-bottom-up-component-assembly/4-6 Sample File.f3d`,
  object 170, 329 bytes, class version 4): header and an empty name; a head of flags, not
  decoded: `00 00 00` (11 Forms) or `00 01 00 00 00 00 00` (9) in version 4,
  `00 00 00 00 00 00 00` (3), `00 01 00 00 00 00 00 00 00 00 00` (13) or
  `00 01 00 00 00 00 01 00 00 00 00` (2, the two of `entire assembly v5.f3z`) in version 5;
  a reference to **its edit `E079B079`**; **a list of its T-spline bodies**: u32 n, then
  for each a reference to an object `FA1F0081`, a u64 (301, 312 seen; not decoded) and a
  reference to an object `B7F34D7B` (null in `Lab-04.../3-8 Sample File.f3d`, object
  2635); `00`; a reference to an object `493A89BA` (a base feature has one too); **a list
  (u32 n, references) of body records `D26351F0`**, as many as T-spline bodies; 8 bytes of
  zeros; an s16 GUID text of zeros; `00 00 00`; u32 2 and references to the `493A89BA` and
  the edit; the name (`Form`) and the common end of a feature.
- **Four zero bytes more in later releases**, between the reference to the `493A89BA`
  and the list of body records (`DecorativeVase.f3d`, object 337: offsets 87 to 90, the
  count 1 at 91): in all 10 Forms of stream 8 and in 2 of the 8 of stream 5, whose
  class version is 5 too (`CUBIC TORCH v11.f3d` 642, `Toy Car with Animatiion.f3d` 2708; both empty,
  where the list is a zero count too: 16 zero bytes up to the GUID text instead of 12).
  Not decoded, and the Form's class version does not say it (5 with and without). The
  designs that have them are of later releases by many other classes (in all 8 designs
  with, against all 21 without: `1E5F6CE7` 4 against 3, `2EDC2536` 2 against 1, `5275CBA4`
  4 against 3, `5D89B935` 1 against 0, `834C9DEF` 1 against 0, `8D424E29` 1 against 0,
  `A0A15D26` 2 against 1, `0FAF9824` 9 against 5 to 8): which of them the Form's fields
  follow is not found. A reader tells the two by where the GUID text follows the list.
- **By what it holds:** one T-spline body and one body record 26; two and two 1
  (`BiomechanicalLegProsthesisWithSocket`, object 1970); three and three 1 (`Form Car Body
  Concept - Sample.f3d`, object 8591); **none of either 10** (an empty Form: `Monitor_5-Zoll.f3d`
  11912, the five `Shifter Cover` files 5479, `RightLeg.f3d` 213 and 1913, `CUBIC TORCH
  v11.f3d` 642, `Toy Car with Animatiion.f3d` 2708). An empty Form refers to its edit,
  its `493A89BA` and the common end only, and no body record of the design names it as
  its maker: it made no body.
- **A T-spline body `FA1F0081`** (class versions 10 and 11; 4-6: object 2036, 731 bytes):
  header; `01`, u32 1, s8 `BASEFEAT_PM_BODIES_REF` (version 11 has s8 `AGD_FRAGMENT_INFO`
  with its fields in front), s8 `Vector`, s8 `PassiveRefMetaType`, u32 1 and a reference to
  **the body object `D3937028` of the body it gave** (below); texts of its material and
  appearance; references to the Form, to the container `CD57BC48` of its component, to an
  object `22709494` and to an object `702B9CD2` (holds six f64: a box). The T-spline
  itself is a member `TSplines.BlobParts/TSpline.<guid>.tsm` of the archive: not read.
- **The body a Form gives** is one body object `D3937028` with the tag
  `FORMFEAT_DM_SUBD_REF` (a base feature's body has two objects, "Base features"); it
  refers back to its `FA1F0081`. The Form's body record names it and the Form as its
  maker. It is the timeline's body: 30 of the 31 are listed by their component's `.smbh`
  (4-6: key 18, object 2181), none by a `.smb`; one by no blob (`4-4 Sample File.f3d`,
  object 1997: a surface of one face a Split used as its tool).
- **The edit `E079B079`** (4-6: object 176, 129 bytes): header, empty name, `00 00`; a
  reference to the Form; u32 n and n references to **copies `C46D3EEB`**; `5e 00 00 00`
  and an f64; references `5FBE538E`, the state `6CCF41D5`, the Form again; the end of a
  timeline entry with the reference to the item list. Every Form has one, an empty Form's
  with no copy. It has as many copies as the Form has T-spline bodies.
- **A copy of the edit** (4-6: object 2177, 200 bytes, class version 1): header, empty
  name, `00 00`, **its number** (u64), as the copy of a face has ("The face a selection
  names"); two s16 GUID texts (they name the design and the component, not the body); u32
  2, u32 0; a reference to an object `CB4F4CC2`, which refers to a `90055C05` whose u64 is
  the id of a T-spline body of the Form.
- **The copy's number stands in the list `E55D0457` of the component's `.smb`, and the
  record of that place is a `body` record of `t_spl_sur` faces: the T-spline body as
  faces, as the Form left it** (the rule of "A face picked for a fillet or a chamfer":
  the k-th number of the list is the k-th record after the header record). So for all 31
  bodies. That body against the Form's body in the `.smbh` (faces, vertices, box of the
  vertices), for the 26 Forms of one body: the same in 19, e.g. 4-6: number
  0, record 1 of a `.smb` whose head counts 2 records at the top (the header and this
  one; its list has no key), 6 faces, box (-55.7574, -42.1608, 10.0738) to (55.7574,
  42.1608, 70.5168) mm in both; `Lab-03.../2-16 End Result Sample File.f3d`: 32 faces and
  41 vertices in both; `Lab-06.../5-3 Exercise File.f3d`: record 7, 15 faces and 19
  vertices in both. Different in 6, where features behind the Form changed or moved its
  body: `Bottle Sample.f3d` 31 faces kept, 123 stored, and `Bottle Sample - Small.f3d` 31
  and 70; `SocketForLegProsthesis.f3d` 26 and 56; the two designs of `entire assembly
  v5.f3z` 33 and 46; `RightLeg.f3d` Form 1957 (4 faces in both, at another place). The
  last is 4-4, whose body no blob lists. In the car (`Form Car Body Concept -
  Sample.f3d`) the body 13390 has 18 faces kept and 41 stored. SolidCraft builds the
  stored solids from the kept body as an import feature at the Form's place in 2-16 and
  4-6 (the Form alone), 5-3 (two boxes, the Form, a Move of a box's body), 7-4 (the
  Form's body a surface; a sketch and an extrude) and 7-5 (the surface, thickened:
  "Thicken").
- **Which copy is which body of a Form with several is not read.** All copies of such an
  edit name the same T-spline body through their `90055C05` (the Form's last one: the
  three copies 66, 67, 68 of the car name 12863; the two of the prosthesis 9306). By their
  boxes the k-th copy is the k-th T-spline body in the three of the five where the body
  was not changed later; no byte that says so was found.
- **A Form's body may be an open surface**: one `t_spl_sur` face in `Lab-08.../7-4 Example
  File.f3d` (body 5023; the same in 7-5, 7-6, 7-7), `Lab-03.../2-17 Surface Modeling
  Example File.f3d` (Form 1267), `DecorativeVase.f3d` and 4-4. Its kept record is a
  `body` record all the same.
- Not decoded: the head's flags, the u64 beside each T-spline body, `493A89BA`,
  `B7F34D7B`, `22709494`, the `.tsm` member, and what in the file pairs the copies of an
  edit with the bodies.

#### Parameters

One object `7A6A3D31` for each parameter, user or model: 128,993 read, 25 not (samples of
the misses: design 54 of `641992bb91ff0366c027` object 703, `Afterburner_Assembly.f3d`
30338). 1334 designs have parameters, 317 have user parameters.

After the header (19 bytes): `lead` bytes; s16 the comment; u32 the number N; a reference
to its parameter item (**null = a user parameter**, 4272); s16 **the expression** as typed
(`6 mm`, `35 °`, `0.5 * d21`, `Panel_Width - ( 50 mm + 50.8 mm )`, `0.10 "`, `'text'`);
`mid` bytes; s16 the role; from class version 7 one more s16 (empty in all but 365); s16
**the unit** (`mm` 87592, `deg` 27481, empty 9076, `in` 3849, `cm` 551, `Text` 365, `m`
51, `rad` 10); s16 **the name**; f64 **the value**; `00`; a reference to the container
`B0556F58`. The object ends there.

| Class version | `lead` | `mid` |
|---|---|---|
| 5 | 3 | 5 |
| 6 | 7 | 5 |
| 7 | 8 | 9 |
| 8 | 8 | 10 |
| 9 | 12 | 10 |
| 10 | 12 | 11 |

- **Value**: in cm for a length and in radians for an angle, whatever the unit text
  (`35 °` → 0.6108...); a `Text` parameter has 0. Checked: value = number × the unit's
  factor for every expression that is a plain number with its unit (mm 78667, deg 26885,
  in 3342, cm 551, m 51, none 8624: all). 10,809 expressions are not plain numbers (567
  designs); the value is still the evaluated one.
- **Name**: a model parameter is `dN` with N the number field (115368) unless renamed
  (9348); a user parameter has its name and the role `User Parameter` (in the language of
  the design: `Benutzerparameter`, `Parámetro de usuario`).
- **Role** says what the parameter drives, with a counter at its end in sketches
  (`Linear Dimension-2`): Linear Dimension 23324, TaperAngle 16281, AlongDistance 15672,
  Diameter Dimension 8152, alignAngle and alignOffsetX/Y/Z about 4814 each, Radius 4754,
  TangencyWeight 4236, Distance 2345, Radial Dimension 1649, countU 1647, Side1Offset
  1626, Angular Dimension 1283, ProfileOffset 1274, AngleZ 1258, HoleDiameter 743,
  TipAngle 743, HoleDepth 676, AgainstDistance 572, Side2TaperAngle 470, AlongAngle 393,
  TotalAngle 363.
- `lead` and `mid` are zeros in nearly all; `lead` holds a small number (0 to 6) from
  class version 6 and `mid` a 1 in its last or second-last byte on user parameters. Not
  understood (favourite, or shown in the list, would fit).
- **Parameter item** `D91D429C` (120648; `A085449A` 3829, `E5460B7B` 235): a reference to
  the feature that owns it, f64 the value again, a reference to the parameter, u64 the
  number, then references to feature, state and item list. **A feature or a sketch
  dimension names its parameter through its item**: the feature's object holds references
  to its items, each item one to its parameter, and the parameter's role says which input
  it is. A sketch feature lists the items of its dimensions.
- **Table** `E276745D`, one for each component: after a list of references, (s16 name,
  reference to the parameter) for each. Samples with user parameters and expressions:
  `Wallet_Exercise Challenge_CAD.f3d` (object 178), `PrintNC V4 Metalcutter
  V4.0.39-B1.f3d` (190, 2758), `Roof+Mounted+Solar+Panel+Array+IND.f3d` (197, 202, 203).

#### Sketches

- **Sketch feature** `8DA771B7`: the list of its parameter items, a reference to the
  sketch `44A64366`, a reference to its placement `7B6C3C2D`, an s8 GUID, the list of its
  parts (the plane selection `5A1BF548`, the placement, the items), its name (above), its
  states, and an f64 that looks like the seconds it took to compute.
- **Sketch** `44A64366`: attributes; s16 an id text (`1_198`); the list of its
  constraints; the list of its dimensions; a reference to the sketch feature; the list of
  its entities (points, curves, dimensions); a reference to `5275CBA4`.
  - **The matrix a sketch holds.** In front of the reference to the sketch feature
    stand: u32, u32 (7 in class version 18, 6, 2 in older ones), a byte 00, **a flag byte:
    01 no matrix, 00 and 16 f64, a rigid matrix by rows (cm)**, then a list of references
    (u32 count; 0 in most), a reference or 00, in class versions 14 to 18 a byte 01, and
    the reference to the sketch feature. So the matrix ends 6 bytes in front of that
    reference where the list is empty and the reference in front of it null (1072 of the
    1595 in versions 14 to 18; 5 bytes in versions 11 and 12, 16 with the reference, more
    with a list). 1790 sketches of the corpus hold one, 7113 none; the byte in front of it
    is 00 in all. Sample: sketch 1669 of `CleanArm-01.f3d`, matrix at offset 122, rows
    (0, −1, 0, 0) (0, 0, −1, 0) (1, 0, 0, 9.2); sketch 269 there has the flag 01.
    - **What it is** (inferred): where the sketch's component stood in the design. It is
      the transform of an occurrence of the same design in 833 of 1072 (`CleanArm-01.f3d`:
      that of occurrence 1635 of the sketch's component 1584); the other 239 were not
      looked into (a chain of occurrences, or an older place, would be cases).
    - **An extrude's direction is often the sketch's normal turned by this matrix** (the
      direction in the design's coordinates): extrude 1730 of `CleanArm-01.f3d` has the direction
      (0, −1, 0), its sketch the normal +Z in z = −34 mm, AlongDistance 6 mm; M · (0, 0, 1) =
      (0, −1, 0), and the stored body lies in z −34 to −28 mm. Not always: with M turning the
      normal round, the direction is the normal as the component has it in 111 extrudes of the
      files up to 20 MB (`3965 MPRLS Pressure Sensor.f3d` 1553) and the turned one in 87
      (`base_link` 17409 of `quadruped-v2-may-2026.f3z`). No byte was found that tells the two
      apart, and none is needed: the body runs along the sketch's own normal wherever the
      stored faces tell (the first 111 of 111, the second 43 of 43)
      ("An extrude runs along its sketch's normal").
- **Placement** `7B6C3C2D`: 16 f64, a matrix by rows (world = M · (x, y, z, 1): the
  origin is M[3], M[7], M[11], the x axis M[0], M[4], M[8], the y axis M[1], M[5], M[9]).
  **Absent as bytes when it is the identity** (the object is 128 or 129 bytes shorter:
  231 against 360 in stream 8), as an occurrence's transform is. It starts at offset 49
  to 51 in streams 3 to 5 and at 55 in stream 8; the tool finds it by its last row and
  its orthonormal axes. Sample on XZ: design 3 of `43c180f4a9531a95f395`, object 214:
  x = (1, 0, 0), y = (0, 0, −1), so the normal is +Y.
  **It does not say where the sketch stands**: the frame does (next).
- **A frame's axis can be a hair short of a unit**: y (0, 0, 0.999999978) in the frames of the
  sketches 370 and 2033 of `github/skifli__splad/production/Splad v25.f3z`; a normal made of
  the axes is brought to length 1 before it is compared.
- **A sketch stands on its frame `F47A46FB`**, whatever placement its feature names. The
  sketch lists the object: a matrix by rows as the placement's, at offset 22; without one it
  is the identity (24, 34 or 74 bytes; 152, 162 or 202 with one). Some are written from
  numbers of single precision, their axes 4.4e-8 off unit length (`Splad v25.f3z`, sketches 370 and 2033 of
  `Case Bottom`). The sketch's coordinates, with the frame, are the component's; for a component
  that takes the sketch from another one the holder's transform goes in front ("Which
  sketch"). The two differ in 924 of 9223 sketches, in 121 files (files under 120 MB), by a
  turn, a shift or a shift within the plane. The placement of such a sketch names two joints
  `549FBB80` in the samples looked at, and may be the frame moved by the component's
  position (inferred).
  - **Proved on the stored faces** (files up to 20 MB, 675): of an extrude of one side by a
    distance from its profile's plane, the stored planes that carry its operation's tags
    ("The operations of a face"), measured along the sketch's normal from its origin, hold
    the distance. Of the component's own sketches with frame and placement different, 276
    extrudes: with the frame the plane is there in all but 2 (182 of them with the placement
    too: the shift lies in the plane), with the frame only in 85, with the placement only in none.
    In the 2 neither has it (the face is gone by the look).
  - By whole histories: `LampDiffuser` of `TinyEngineer.f3d` (frame 3759540 with the origin
    (5.12, 0, 0) cm, placement 3759551 (5.12, 5.595, −3.7055); the axis line's copy and the
    stored solid agree with the frame), `rods` of `single puller  with rubber band (v4).f3z`
    (placement origin (87.5, 15.38, 4.88) mm, frame (87.5, 0, 0)), `Component` 5057 of `Engine _
    Piston & Crank Shaft v1.f3d` (sketch 4809: (0, −122.5, 55) and (0, 0, 190)).
  - `Shifter_Cover v9.f3d` has both users on one sketch, 3043 (feature 3047): its own
    component `Strap` 1842 uses it on the frame, `strap v1` 2934 with the transform (a quarter
    turn, (11.014, −11.131, 0) cm), whose product with the frame is the placement.
- **The plane it was made on**: the selection `5A1BF548` (s16 `$`, s8 GUIDs of the
  component, a reference to the frame). The frame `CC54ECAD` holds at offset 22 nine f64:
  origin, u, v of the selected plane (orthonormal in 4251 of 4251), and leads through
  `CB4F4CC2` to `90055C05`, whose u64 at 21 is the object id of the plane. Origin planes:
  XY u (1,0,0) v (0,1,0) 1938; XZ u (0,0,1) v (1,0,0) 581; YZ u (0,1,0) v (0,0,1) 393; 1292
  other planes (construction planes: the same class with an origin). **The frame's u and
  v are not the sketch's axes** (on XZ the sketch's x is (1,0,0)): those of `F47A46FB`
  are. Open: 487 sketch features have a selection without a frame and 6146 none that the
  walk over references found (a sketch on a face would be one case; not looked at).
- **Entities** carry attributes (s8 name, s8 `IntrinsicMetaTypeuint64`, u64); the fields
  start after the last attribute. Coordinates are cm in the sketch's system.
  - **Point** `C2CEDAE7` (783,779; subclass 1798): attributes `EntityGenesis`, `pt_tag`;
    a reference to `362B7EC3` (which lists the curves at the point); 8 bytes; 3 f64 x, y,
    z. Holds for class version 11 on every stream. **Class version 10 (stream 3 only,
    19663 points) has another layout, not found** (offsets 0, 4, 5, 8, 9, 12, 16 after
    the reference tried against the lines).
  - **Line** `DCA267ED` (313,358): attributes `crv_primary_id`, `crv_secondary_id`; class
    version 2: 12 f64 = start, end − start, unit direction, normal (0, 0, ±1); class
    version 1: 9 f64 (no normal); then a reference to its end point and one to its start
    point. Checked against the points (start = start point, start + vector = end point):
    version 2 301,323 of 301,323; version 1 3788 of 3788 on stream 3 with points of
    version 11 and 3481 of 3486 on stream 4.
  - **Circle and arc** `F0130424` (224,853): 12 f64 = centre, normal, reference
    direction, radius, start angle, end angle (0 and 2π: a full circle, 71,189; arcs
    157,956; counter-clockwise about the normal from the reference direction, not checked
    against a solid), then a reference to its centre point. Centre = centre point in
    219,033 of 219,033 on streams 4 to 8.
  - **A line, circle or arc that is construction geometry** is told by 12 bytes behind its
    references: a line's two, or a circle's centre and two more (`00` each for a full
    circle, the end points for an arc). The kind is 0 for a curve that bounds, 1 for
    construction geometry; a 2 is rare and not explained (a centre line?). Its place, by the
    stream's version:

    | Stream | Kind | Constant |
    |---|---|---|
    | 8 | byte 7 | bytes 8-11 = `00 00 00 01` |
    | 5, and the newer files of 4 | byte 6 | bytes 7-10 = `00 00 00 01` |
    | 4 and older, where byte 7 is 1 | byte 0 | bytes 1-3 = 0 |

    Evidence: the centre rectangles of `soldering jig v4.f3d` have four sides of kind 0 and
    two diagonals of kind 1 (sides 128353 to 128356, diagonals 128357 and 128358; 128232 to
    128235 with 128236 and 128237; 94282 to 94285 with 94286 and 94287). In 19 files (every
    40th) some 2,500 curves that a profile names have kind 0, but for a circle of kind 1
    (`z_mount_rear.f3d` 38884) and a line of kind 2 (`Roof+Mounted...` 9929); 209 that no
    profile names have kind 1. The other
    bytes and the same flag of a spline or an ellipse are not found.
  - **Spline** `D82E012F` (42,354, class version 3 in all): attributes `crv_primary_id`,
    `crv_secondary_id`; then
    - 8 bytes (`ff` × 8 in 22,310, else a small number: not explained);
    - the head of a second part: `03 00 00 00`, three digits, **the spline's own id**,
      u32 0;
    - a reference to a `2243F105` object; u32 0; f64 (0 in most, > 0 in about 1,300: not
      explained);
    - 5 bytes (`00 00 00 00 01` about 40,800; `00 00 00 00 00` 535; `03 00 00 00 01`
      205; `05 00 00 00 01` 7), **or 1 byte in most splines of stream 3** (`01` 731, `00`
      9; 6 of stream 3 have the 5): which of the two is told by what follows only;
    - three references: the curve object `F81C561A`, the **end** point, the **start**
      point (`C2CEDAE7`; the end point is the last control point and the start point the
      first in 41,474, not in 81; 15 have null point references);
    - 2 bytes (`01 00` in most, `00 00` 67, `01 01` seen), **u32 the degree**, f64 1e-9
      (in all: the mark the lists are found by);
    - three lists, each **u32 count, u32 room (≥ count), u32 8**, then count numbers
      (the room is not filled: object 1549 of `MountainBike.f3d` has knots 101 of 190,
      weights and points 95 of 190): the **knots**, the **weights** (count 0 in 23,847,
      all 1 in 17,641, rational in 79), the **control points** as 3 f64 each, cm;
    - a tail of 119 to 159 bytes (319 on stream 3): f64 about 1e-12, `01 01`, …, f64 1,
      references, the owner. Not read.

    Knots = points + degree + 1 in all. Degree 3: 28,195; 5: 9,283; 2: 4,088; 1: 1. The
    knot range is not always 0 to 1 (object 331 of `[a]_latch.f3d`: 0 to 0.9095542).
    Inner knots of the degree's multiplicity are common (pieces that meet with a corner
    or a tangent only: object 2297 of `Cable Chain Guide for Centre Gantry v9.f3d`). 19
    are closed (first point = last: object 693 of `LeMond Promaster.f3d`), 9 do not start or end with degree + 1 equal knots
    (object 194673 of design 2 of `09a07846423dc09621de`), 469 leave the sketch's plane.
    **Against the stored solid**: spline 331 of `[a]_latch.f3d` (degree 3, 10 points,
    sketch placement origin 0, x (0,1,0), y (0,0,1)) and the edge the extrude left at
    x = 5.3 mm lie within 0.000822 mm of each other with the same ends; the stored edge
    is a refit (13 points, other inner knots; the solid's tolerance is 0.005 mm), so
    points and knots are not the same numbers. An edge stored with the sketch's own
    points has not been found. **No profile bounded by a spline or an ellipse is
    checked by a built history**: in the 2412 designs one profile with such a curve is
    reached at all (the ellipse of extrude 1650 of `Device Clip.f3d`, whose component a
    fillet stops); the components that come in hold their splines in sketches whose
    profiles are lines, circles and arcs (design 19 of `641992bb91ff0366c027`: 94
    splines). What SolidCraft makes of a stored spline is in `docs/WORKING-NOTES.md`.
  - **A spline's handle** `AE42BAB6` (a line subclass, 406): a reference to a `362B7EC3`
    object that names the handle and a spline, then the line's numbers (start, end −
    start, …). 387 of the 403 whose numbers are read pass through a point of a spline of
    their sketch along its tangent there; 12 touch no spline that is read and 4 one
    without being tangent (design 1 of `e9f0e066150def5c563b` object 6259). Owned by the
    sketch, with a `crv_primary_id` of its own; named by `4224E565`.
  - **Ellipse and elliptic arc** `FF23079A` (2746, class version 2): 13 f64 = **centre,
    direction of the first half-axis, direction of the second, first radius, second
    radius, start angle, end angle**; point(t) = centre + a cos t · m + b sin t · n. Then
    five references: the centre point, the point at the end angle, two axis lines
    `58751243` (null in 2720), the point at the start angle. Centre = centre point in
    2654 of 2654; the two end points are the curve at its angles in 2455 of 2455 arcs
    (points of class version 11). A whole ellipse runs 0 to 2π and has null end points
    (213). End > start and end − start ≤ 2π in all; the start is in 0 to 2π in all but
    one. m × n is +z in 2727 and −z in 5 (whole ellipses: object 67149 of design 3 of
    `235cd3591bf547e48203`); 4 are off the plane (object 2398 of
    `BKHM12_BF12_Risers.f3d` of PrintNC). The first radius is the longer in 2732, the
    shorter in 4 (object 488 of design 68 of `d1d000b9f9f6258756fb`). The two directions
    are square to 1e-8 only in the 10 near-circles of design 2 of `337d813052be66b94447`.
    **Against the stored solid**: ellipse 590 of design 69 of `d1d000b9f9f6258756fb`
    (centre (0,0), m (0,1), n (−1,0), radii 0.6 and 0.35 cm; sketch placement origin
    (−0.08,0,0) cm, x (0,−1,0), y (0,0,1)) is the edge of its extrude in the stored
    solid: `ELLIPSE` of 6.0 and 3.5 mm at (−0.8,0,0) and (0,0,0), major direction (0,0,1),
    normal (1,0,0). No ellipse of the corpus is checked by a built history yet (the
    components that hold one are refused for something else).
  - **An ellipse's axis** `58751243` (a line subclass, 52, all named by an ellipse): a
    reference, then the line's numbers: the whole axis (2 × radius along the half-axis'
    direction) in 46 of the 52; 6 were not matched (ellipse 26642 of design 3 of
    `235cd3591bf547e48203`). Owned by the sketch, with a `crv_primary_id` of its own.
  - **A cut ellipse in a profile**: the pieces are numbered along the angle from the
    start angle, as a circle's. Design 100 of `d1d000b9f9f6258756fb`, ellipse 6447 (m
    (0,1), n (−1,0)) cut at its angles 0 and π by lines 6682 and 6690: the outline of
    extrude 6525 takes "piece 2 of 2" with the lines to its left (the far half, π to
    2π: the ellipse and the area between it and the lines), its region 1 "piece 1 of 2"
    (0 to π, the near half).
  - **A profile whose curves the sketch no longer holds** (a stale curve id). A record
    of a pieces object can name a `crv_primary_id` that no curve of its sketch has. Over
    the 69 `.f3d` files with such a record: 40491 records name a curve the sketch holds,
    1563 an id that no object of the design has, about 213 an id that only curves of
    other sketches have (the ids are counted in each sketch, so that is the same case).
    None is a curve of a class not read. Whole corpus: 193 components in 100 files have
    such a profile, 35 in 24 files nothing else in the way.
    - **Proved**: the sketch was changed after the pieces object was written, and the
      object was not written again. Extrude 410 of `single chanel pipette holder
      (spring).f3d` (pieces 424, sketch 306): entry 0 names circle 132, which is gone;
      the sketch holds circle 4698 (id 301) of the same radius 0.2375 cm at another
      centre, which the later extrude 5334 uses alone (the body kept of 410's step has
      one circle cut, 8250 to 7806.99 mm³, where the rule below cuts the new one too:
      the solid at the end is the same, 5334 cuts it). Extrude 527 there (pieces 13971,
      sketch 446): lines 436, 437, 439, 144 and the id 441 with secondary 443; the sketch
      now holds arc 14644 (id 482, secondary 494) in that place. Extrude 543 of design 69
      of `d1d000b9f9f6258756fb` names curve 126; the sketch holds circle 124, ellipse 128
      and its axes 131 and 134 (the same in design 56), and the stored solid has the
      ellipse as the sketch has it now. So **the stored solid follows the sketch as it is
      now**, not the pieces object.
    - **No table from an old id to a new one was found.** The profile holder `2CA5A1CD`
      also references an object `2DF7DA30`, the selection `4BD53E5A` an object
      `C46D3EEB` (two GUID texts and a u64): neither holds an id of a curve or a
      coordinate. The old curve's geometry is nowhere in the stream.
    - **Proved by built histories** (each equals its stored solids):
      1. *The records left close the loop alone, each cut as it says*: the loop is
         theirs. Design 10 of `e6fc9352b0cb72a9a198` (`Top_Assembly_112926.f3z`, Front
         PCB): 8 records, 124, 127, 129 and 132 gone, the lines 106, 126, 131 and 108
         close it. Design 36 of `bd646639bbccaebafc36` (`FlangeCutter.f3z`, AirCyl
         v14), opened alone: 14 records, 107 and 105 gone. (Design 35 of `e6fc...` has
         a loop of 389 and the gone 387, which 389 closes alone; its component is
         refused for other reasons, so not checked.)
      2. *Whole curves of the sketch that the loop does not name close it in the place
         of the gone records*, where every gone record is "1 of 1", the records left are
         cut by each other alone as they say, the curves are as many as the gone
         records, each runs as a record says, and only one such set exists. Design 9 of
         `d190c38143724d85c1b9` (`the-circuit-graver-ii v42.f3z`): extrude 126023
         (pieces 126037, sketch 125892; test-indicator-holder) names lines 108, 110, 112
         and the gone 113, the sketch's fourth line closes the rectangle; extrude 228284
         (sketch 228247; test-indicator-holder-plate) the same.
      3. *The sketch as it is now closes the loop in one way alone.* Where rules 1 and 2
         give nothing, and for a loop with every curve there that does not chain: each
         record left gives one piece of its curve, the piece it says where the curve is
         cut by the loop's others into as many pieces as the record says, any one piece
         of it where not; whole open curves of the sketch that the loop does not name
         close what stays open, as few as do it, in either sense; a gone record gives
         nothing. Used when exactly one such loop exists with the fewest curves.
         Built and equal: `[a]_z_chain_retainer_bracket_x2.f3d` (pieces 764 and 893:
         four lines named, which no longer meet; the fillet arcs 206, 210, 214 and 218
         now stand at the corners), Bell of `TinyEngineerBellButton.f3d` (the same
         kind), XRollerShim of the six `PrintNC V4 ...f3d` and Enclosure Left Side of
         `DIY_Electronics_Cabinet_v68.f3d` (a gone side that is several curves now),
         the two panels End Unit Right of `Teaching+Wall+IND (1).f3z` (cut counts that
         are no longer the sketch's).
      4. *A hole of which no curve is left is no hole any more.* LampBase of
         `TinyEngineer.f3d`, RCM Left Panel USB WiFi Plate of `RCM_f360_archive.f3z`.
         An outline with no curve left stays unread.
         Before it rules 2, 3 and 5 lend no construction line, circle or arc ("Entities"): it
         bounds no region.
      5. *The loop on the sketch cut wherever its curves meet.* The `crv_primary_id`s of
         a sketch grow with time, so a curve with an id above every id the profile names
         is younger than the profile, and so is one that kept the primary id of a gone
         record under another secondary (`Microfluidic.f3d` pieces 9617: 249 with 412,
         now 249 with 1278 and 1279). Three things a sketch edit did, each on bytes:
         - *New curves cross or cut the old ones, which bound in part*:
           `Pinion.f3d` pieces 7349 (the new line 200 crosses circle 113) and 7271
           (several lines on each other on y = 28).
         - *A curve the loop names is still there and bounds nothing any more*:
           `TinyEngineerBellButton.f3d` pieces 5284697 (line 265 at y = 15; the side is
           the new line 271 at y = 13.5); `TinyEngineer.f3d` pieces 195736 (lines 103
           and 171 beside the rectangle 133-136) and 43482 (267 and 270).
         - *Most of the loop was drawn again*: `Optical Path Casing.f3d` pieces 2563 (one
           line left, 181 on y = 5.0067; the rectangle 453-456 from (-1, 5) to (19, 9)
           is new; the line itself bounds nothing), the pipette holder's pieces 424
           (its one circle gone, one new circle).
         - *A curve that closes alone is not the loop when a record has it in parts*: extrude
           1483 of `Component` (id 100, design 5898a3a5) in `entire assembly v5.f3z`
           (pieces 1497, sketch 1376): circle 152 is left, "1 of 2", the lines 156, 158 and
           161 are gone and drawn again as 166, 172 and 174. The loop is the circle's larger
           arc with the arm of the new lines (47241.1836 mm³, as stored; 28981.19 with
           the circle alone).
         Built and equal: Casing (the one component of its design), Base of
         `TinyEngineerBellButton.f3d`, DeskTop and BottomCover of `TinyEngineer.f3d`
         (BottomCover's Extrude6: 30 of 38 curves gone), Plate of `Annelise.f3z`,
         Spacers of `Robotito v3.f3z`, top-cap and knob-bracket of
         `the-circuit-graver-ii v42.f3z`, a Component of `Claw2D2 v41.f3z`, 24VoltPS of
         `FlangeCutter.f3z`, Blank of `EnderWire-Open-Initial.f3z`.
      6. *A record "k of n" that still holds tells which new curves bound.* Asked before rule
         3: among the loops new curves close (younger than every id named, no construction
         geometry), the one in which every record left has the count and the piece it says.
         `soldering jig v4.f3d` Extrude3: each of its loops lost a side; rule 3 closed it with
         the old line further out, on which the line left is one piece, though its record
         says it is cut. With the new lines 75787 and 75789 the loop is 14.55 to 23.55 by
         39.67 to 51.67 mm, every record holds, and the history is exactly the stored solids.
    - **Two whole circles on each other can start at opposite points**
      (`Caliper - Back - Setup.f3d` pieces 14327, `TinyEngineer.f3d` pieces 6636907 and
      6636981): a record each, one circle of the outline.
    - **The same without a gone id.** `profile-pieces` (a cut count that is not the
      sketch's) and `profile-open` are this staleness too, not a tolerance of end
      points: over the 55 files below 100 MB whose first reason is one of the three
      refusals, the ends of a loop that does not close lie 1000 tolerances or more
      apart in all but 3 loops (`Halo Controller`, `FlangeCutter.f3z`). Loops
      refused there, each once: a cut count that differs 88 (the record says fewer
      pieces than the sketch cuts now 34, more 30, both in one loop the rest), a gone
      curve that was cut 73, gone curves all "1 of 1" 67, no curve left 42 (a single
      record 30, 15 of them holes), not closed 30. Samples: `ElbowBracket.f3d` pieces
      526 (the gone line 119 from (0,30) to (5,30) is the lines 149, 152 and 151
      now); `mira_main_body.f3d` pieces 14295 (arc 3117 "1 of 2" now ends on arc 2631);
      `front_idler.f3d` pieces 16598 (the offset arcs 171 and 180, "1 of 1", now cross
      arc 121 0.05 mm inside it); `sr42-keyboard.f3d` pieces 14426 and 73688 (lines
      that said two pieces are whole, a line twice in a loop as "1 of 2" and "2 of
      2" is cut in three by the loop's curves); `z_mounts_front.f3d` pieces 47114
      (the lines 189 and 192 are named and end on nothing the loop names).
    - **The faces the extrude made tell the regions.** Its start faces, tag `(1, op)`, stand
      in the blobs of the bodies as for a sketch text (below, `(1, op)`), and their edges
      are the outline Fusion used, whatever the pieces object says. Over the 679 files with a
      name of their own: 404 stale profiles that rules 1 to 5 read have such faces whole, with
      all edges on the sketch's curves; 315 have the same regions, 89 others. Opened with
      either: where they differ the faces are right (`ServoSizingTester` and `DeskPad` of
      `TinyEngineer.f3d`, `DisplayCover` of `TinyEngineerLcdCabinet.f3d` equal the stored
      solid only with the faces' regions; no component does only with the rules'). Of the
      profiles the rules refuse, the faces read those of over 30 components: confirmed
      `Dome Top Half` of `Shifter Cover.f3d`, `Binder` of `TinyEngineerLcdCabinet.f3d`,
      `tensioner1` of `MOD_JOINT.f3z`, `Orbiter Mount v0` of `RCM_f360_archive.f3z`, one
      Component of `Claw2D2 v41.f3z`, `3B YFrame-BKHM Drill Guide` of `PrintNC V4 Woodcutter
      V4.0.38.f3d`. Not read so: faces not kept whole (37 profiles), none
      kept (13), an edge off the sketch's curves (10), an edge that is a part of a spline
      (7 before such a part was cut out of its spline, `Nurbs::part`; 1 since). In a body, two faces share each edge; the way round an arc is read from the edge
      itself (`brep::Edges`).
    - **They tell more than a profile whose records all hold.** Extrude1 of `bearing-cap` in
      `the-circuit-graver-ii v42.f3z` (feature 19937): every record closes with the sketch's
      curves as it says, one of them the arc of radius 13.5 mm; the side face the extrude made
      there has radius 13, the sketch's other arc. By the records 4887.224 mm³, the file's step
      5095.354, the half ring between the arcs (10 mm high) and what it closes more. With the
      faces' regions the step is met, as in Extrude1 of `stepper-bracket` (4932.04 by the records,
      7817.14 stored) and a third Extrude1 of that design. Over 587 files below 10 MB: 12174
      extrudes with the same regions either way, 1780 without whole start faces, about 60 with
      others; of those opened none is better by its records.
    - **A side face's number can stand twice, and a start face can have lost a part.** One edge
      of the profile whose side face a later feature cut in two is two edges of the start face and
      two side faces of one number (`btt-hdmi-5-prusawire-mount.f3d` Extrude5). A join takes from
      its start face what lies on the body it joins, and the blob can keep the whole face and the
      cut one (`C01_2_base_snapshot.f3d` Extrude8): the whole one is that whose straight edges all
      lie in the extrude's own side faces.
    - **An offset curve stands on the start face as a rational spline of degree 5**, its weights
      all 1 where they were looked at (the gears of `end effector.f3d`, 75 poles each; `Closed_Exhaust_Plate_MM.f3d` Extrude2), so a
      plain spline; in the sketch as its own spline: `IC Bike SE v8.f3d`, Extrude23 (object 47904), a whole start
      face whose spline edges run along the sketch's curves. Its regions are the right ones: the
      body after Extrude23, 24 and Combine1 is that of the file's steps 3, 4 and 5 (15074.0546,
      19705.9563, 26861.1333 mm³).
    - **A blob that keeps the body at two times can hold two start faces, whole and cut**, and the cut
      one can have as many edges as there are numbers by chance: `body.f3z` Extrude2 (1099), 72
      side faces of 32 numbers, start faces of 36 edges (351.65 mm², the file's ring of 703.31 mm³
      over 2 mm) and of 32 (237.78 mm², the footprints of the four pillars it was joined to gone).
      An edge cut in two makes two side faces of one number, so the share of the side faces one body
      has (72 / 2 = 36), when it is more than there are numbers, tells the whole one.
    - **A start face kept beside others that are gone does not tell the whole profile.** The
      side faces are numbered from 3, one for each edge of the profile, so the highest number
      less 2 says how many edges it has at least. Of the refused profiles whose kept start
      faces all run along the sketch's curves, most have fewer: `DUAL Encoder.f3d` Extrude29
      (21757) 14 of 16, `Case_Revision 1 v52.f3d` Extrude9 (1729, five versions) 34 of 42,
      `Iteration 1.f3z` Extrude13 (63395; one face touches itself at a corner) 29 of 39,
      `Main.f3z` Extrude8 (7794) 6 of 7, `PrintNC V4 Metalcutter V4.0.39-B2.f3d` 4567283 37
      of 65. Tried on the kept faces
      alone, Extrude1 of `XY Cable Chain Bridge` (PrintNC) is 1126.4 mm³ short of the file's
      step 2. **Alone it does tell where its edges all lie in the extrude's own side faces**:
      `SINGLE Encoder.f3d` Extrude16, 28 edges, the numbers 3 to 29 without 27. Its sketch was changed
      under the profile (a strip of 27 by 2.5 mm between the outer line and the hole is open now)
      and the records' loop closes round the outside, six regions for one; the face gives the
      17135.159 mm³ of the file's step 12, and every step up to Extrude18 is the file's. Lead: each side face left has material on one side, which names a
      region of the sketch beside its edge; not tried. No whole file waits for it.
      `DUAL Encoder.f3d` Extrude16 (5184) and Extrude29 (21757) are of this kind too. Extrude16:
      the records' loop closes round the outside; its one own start face (10 edges, 294.80 mm²
      by 19 mm = 5601.206 mm³) gives the growth of the file's step 11 (5601.202), though the
      highest number asks for 29 edges. Extrude29: two own start faces (10 and 4 edges, 1327.39
      mm³), the numbers 4, 8 and 9 gone with the edges of a lug the sketch lost. Tried: with the
      union of such faces as the profile in both, steps 6 to 16 are the file's, and the changes of
      volume of Extrude21 to 27 after them. What holds the component then is not the profile:
      the file stores six bodies where its features leave one (24636.039 against the
      stored 24635.391 mm³ of the largest). The others are bodies as earlier steps left them
      (180 mm³, the piece Extrude23 (7081) joins to nothing; the two of 424.382 mm³; two more),
      kept beside the body that took them in, as in `SINGLE Encoder.f3d`. SolidCraft also refuses
      Extrude42 (28434) as written ("has no closed profiles" of its face). So the rule was not
      made: `XY Cable Chain Bridge` speaks against kept faces alone, and no file gains by it.
      Counted over the corpus (2026-12-29, by `--history-blockers`): "loop not closed by whole
      curves" is left in 3 components of 3 files. Extrude29 is the only extrude, and the only one
      nothing else in the reading holds; the others are revolves, which have no such start face,
      each held by more: Revolve1 (238725) of `[a]_cover_bearing_x2` in `ba_drive_units.f3d`,
      and Revolve7 (10856) of `FILTERFINAL v3` in `Original Filter_Challenge Research_CAD.f3d`.
      Of the profiles refused as `profile-open` or `profile-pieces` only Extrude13 (63395) of
      `Iteration 1.f3z` is held by nothing else (two components, the file has two more that are refused).
    - **Not proved, so not used**: (e) rule 3 gives a loop that is not the stored
      solid's in the countersunk screw of (c) and, with
      rule 4, in OSH Silk PCB dummy of `Air_Quality_Sensor_Assembly.f3z`: the check
      keeps their solids. Not looked at: why. (f) One loop of two records that are
      two whole circles of one centre (`TinyEngineerLcdCabinet.f3d` pieces 5330190,
      radii 1.2 and 1.3 mm): which of them the loop is now is not known. (g) A record
      whose primary id two curves of the sketch have, told apart by the secondary
      (`C01_2_base_snapshot.f3d` pieces 39009: 1945 with 1951 and 1952) beside a line
      that is cut now. (h) Curves named by a stale loop that the sketch's unnamed
      curves cut (`z_mounts_front.f3d` above): pieces by every curve of the sketch,
      not tried. (a) rule 2 with three gone records of six (extrude
      225935 of that design, x-motor-mount: gone 301, 298, 296): the history does not
      rebuild; why was not looked at. (b) Rule 1 in design 21 of `d729df378faf06bf78eb`
      (`CNC-Router v34.f3z`, Al-bracket X: gone 1975 "2 of 3", the eight others close
      alone): the history differs in volume, and rule 6 gives the loop another way now, not
      measured (SolidCraft builds no answer for the whole file); in design 15 of
      `e6fc...` (IRM-H638T: gone 234) it does not rebuild. The check keeps these as
      their solids. (c) A gone curve that was cut ("n of m", m > 1) or that cut a curve
      left: trying every unnamed curve of the sketch in its place and keeping the one
      that fits all counts gave a wrong volume on the one component it freed (design 13
      of `bd64...`, a countersunk screw, gone 218): **the counts do not prove the
      curve**. (d) A loop with no curve left (7 entries in the `.f3d` files): nothing
      to go by; the sketch as a whole may still hold the region (the pipette holder's
      circle), a lead not followed.
      (i) Loops the sketch closes in several ways or in none by rule 5: pieces 356193,
      242233, 375262 and 331784 of `pico_keyboard v102.f3z` (body; not looked at),
      the outline
      with no curve left of Enclosure Door (`DIY_Electronics_Cabinet_v68.f3d`, 2253) and
      planet 4 (`MGB_3.f3z`, 62457). (j) Read by rule 5 and not the stored solid: Hexagon Socket Head Cap Screw of `FlangeCutter.f3z`
      (volume), Prusa MK4 Frame of `Prusawire.2026.R1_Modeled_Belts.f3z` (area). In the
      four `PrintNC V4` designs that read it (Drill Guide 10B, pieces 1572121) the loop is
      right where it was compared (B1): each corner of the stored solid that no fillet cut is
      a corner of the loop; the solid also has fillets and holes of 15 mm spacing the
      component's history does not hold. Where they are made was not looked at. In B2
      and B3 the same profile is refused (line 3244 cut in 3, said 1).
    - AirCyl v14 is built when its design is opened alone and fails to rebuild as a
      member of `FlangeCutter.f3z`: not explained.
    One more case of "a profile may be stale" below.
  - `CC039B2C` (93 objects in 89 designs) **is no sketch entity**: an object of
    32 bytes (head, id, empty name, `00` × 7, `01`, `00` × 5; object 187 in most
    designs), without attributes, owned by no sketch. Two seemed long (object 52772 of design
    2 of `0594fe09b788b7a6a823`, 236,385 bytes; object 23810 of design 3 of
    `c05788092c6ae8846bd8`, 38,136) and to hold a `crv_primary_id`: next.
  - **The last object of a stream may have old bytes behind it.** An object's bytes run to the
    next object's, those of the last one to the stream's end, and there the stream can hold
    what an earlier state of the design left. In both cases above the object is the last by
    id; behind its 32 bytes the rest starts in the middle of a word (`is` of
    `EntityGenesis`) and goes on with whole objects: 163 heads in the second, each of an id
    the table gives a place of its own, with other bytes and mostly another class index
    there; of 1405 in the first, 852 ids are no longer in the table. So nothing found by
    searching the last object's bytes (an attribute, the last reference) can be trusted. Circle
    8019 of design 5 of `FlangeCutter.f3z` (187,072 bytes, 460 references to sketches) is such
    an object too: its last reference is no sketch, so its component (`PowerSupplyEnclosureConnectorMountPlate v9`)
    is refused as `curve without its sketch`. Its own end was not worked out: the component
    holds a pattern of features as well.
  - **Lines that shape a text or a spline.** Three line subclasses are drawn with another
    entity. Over the 108 files that hold a curve kind not read or a curve off its sketch's
    plane, no profile names one of them:
    - `16DEFC4D` (1496): the box of a text. Always four for each constraint `8B369926` (base
      `60403D47`), which references the text `E0618268` first, then the four lines. All 374
      quartets are closed, square and in the plane. Behind the attributes (`EntityGenesis`
      among them): two references to its points (`00D157C2`), the head of a second part
      (`03 00 00 00`, a class index as three digits, its own id u64, u32 0), then the line's
      numbers.
    - `EA3B930A` (228): the box of the older text `F0B1AFA3` (57; class version 4, base
      `8E9D588C`; attributes `EntityGenesis` and `txt_tag`, s16 the font, f64 the height,
      s16 the text, references to its four lines). All 57 closed, square, in the plane. A
      reference to the text stands in front of the numbers.
    - `F279874A` (760): the control polygon of a spline. The constraint `73762C3B` (base
      `60403D47`) references the spline `D82E012F` first, then its lines; in 185 of 185 the
      lines join the consecutive control points of that spline. Laid out as `DCA267ED`.
    Both text entities end with the reference to their sketch. The outlines of a text are
    not in the design stream, but in the model blob of an extrude that takes it ("Extrude",
    "A sketch text"); 10 extrudes hold a text selection `92F9A5F4`
    beside a selection of regions (`ba_pulley_align_Tool.f3d` 6592 and 7248).
  - **Conics** (`111A78C2`, class version 1, 24 in those files): a spline of degree 2 with
    weights. Behind the attributes: f64 rho; a reference to its parameter item `D91D429C`, or a
    null one (absent in streams 4 and in some of 5); `01 00`, u32 2, f64 1e-9 and the three
    lists as a spline's (knots, weights, control points); two f64 (the parameter range), three
    references to its points `C2CEDAE7`. Knots (0, 0, 0, k, k, k) and weights
    (1, rho / (1 - rho), 1): rho 0.75 gives 3, 0.5 gives 1. Two of
    `...2006-3309-2 v9.f3d` (1538, 1591) have 4 control points. Smallest sample: object
    1653 of `Geneva Wheel Mechanism v1.f3d`, named by the profile of Cam.
  - **Splines `EE518F9E`** (class version 4): `D82E012F` without its first 8 bytes and without
    its second part's head: the reference to `2243F105`, u32 0, f64, `00 00 00 00 01`, the
    references to `F81C561A` and to its two end points, `01 00`, degree, 1e-9, the lists.
    All seen leave the sketch's plane (object 464 of design 7 of `macro keyboard v2.f3z`)
    and no profile names one.
  - Not read: the subclass of point, and the extra attributes `PCBCurve`, `PCBLayer`,
    `PCBLoop`.
  - **Curves off the sketch's plane.** z ≠ 0 is a place above or below the plane, in the
    sketch's coordinates. Of the 193 sketches with such a curve in those files, 128 have no
    profile, in 26 no profile names one (they are 3D or projected geometry beside the
    profile), and in 26 every profile names curves of one height only: the curves lie in a
    plane parallel to the sketch's. **The extrude starts at the height of its curves, not in the
    sketch's plane**, start "the profile's plane":
    - `round_hydrogel_mould_smaller v5.f3d`, cast: sketch 1094, no placement, four lines at
      z = -0.0234188 cm, extrude 1160 of 8 mm; the stored solid runs from z = -0.234188 to
      7.765812 mm.
    - Link 2 of `Robot Assemble.f3z` (design 6): sketch 819 on y = -30 mm with the normal -y,
      the outline at z = -4.2 cm, so on y = 12 mm; extrude 1003 of 10 mm joins; the solid
      has its faces at y = 12 and 2 mm and none below y = -30.
    In the other 13, all of `MGB_3.f3z` (sketches 512, 551, 582, ...), one profile names
    curves of several heights and curves that run across the plane: what region that is was
    not looked at. A few sketches (370, 1814 and 7933 of `Splad v25.f3z`, 184433 of
    `ROBOTIC ARM.f3z`, 3830 of `Air_Quality_Sensor_Assembly.f3z`) hold curves about 3e-9 cm
    off the plane beside curves in it: a rounding of Fusion's, but more than what counts as in
    the plane.
  - 172,741 of the 532,757 points of stream 8 have z ≠ 0.
- **Constraint** `60403D47`: a list of references to its entities, a u64 attribute, a
  reference to the sketch, a kind code (`40`, `80`, `01` seen; not settled), the
  references again. **Dimension** (`8C780195`, `664AD49F`): f64 the value, a text (`Ø`,
  `6 mm`), a reference to its parameter item, references to what it measures. Neither is
  decoded to a rule: a sketch can be written from its entities' coordinates, fixed.

#### Extrude

`DD405BC2`, 16186 in the corpus (15193 in a feature list; the other 993 are not explained:
deleted features or those of other lists). Sample fully walked: object 374 of design 1 of
`c548c7cd1103f0e1a0e4` (class version 8).

- **Header, a fixed sequence of fields** from offset 19 (all 15150 listed extrudes of the
  2412 designs parse so up to the profiles; a reference is `00` when null, else 11 bytes,
  51 in stream version 3):
  1. `00`; a byte F (1 in 14938, 0 in 212); when F = 1 a u32, the number of **named
     values**, and the values ("The named values" below; 0 in every listed extrude).
  2. A reference, **the object it starts from**: null, or a holder `2CA5A1CD` (859).
  3. Lead bytes by class version: none (5), `00` (6 and 7), two (8: `00 01` in 10708,
     `00 00` in 1993, `01 00` in the 11 board extrudes of "The named values"; not
     explained).
  4. **u32 a, u32 b, u32 c** (below).
  5. **A byte P**: 1 only when the first side's extent is to an object or all (1298 of
     those 1914), else 0. With an extent through all on one side **P = 1 means the extrude
     runs against the direction of field 7**, 0 along it ("Through all" below). With
     an extent to an object it changes nothing seen ("To an object").
  6. A byte Q: 01; 00 in 19, all new bodies. Not explained.
  7. **u32 the start: 0 the profile's plane (13877), 1 an offset from it (391), 2 an
     object (882; 23 of them with no object in field 2)**; then **3 f64, a unit vector:
     the direction**: the sketch's normal in the coordinates of the component, or in those of
     the design ("The matrix a sketch holds"), or neither ("An extrude runs along its
     sketch's normal", below).
  8. Seven references: the **ProfileOffset** item (present exactly when the start is not
     0); the **second side's distance** item (AgainstDistance for two sides; for a
     symmetric extrude by a distance the AlongDistance item a second time, or null as in
     `Micro Class Drone.f3d` 64732 and 83744; its component `Motor Guard`, cut 1 mm to each
     side, gives the stored solids); the **first
     side's AlongDistance** item (null when that side has no distance); `0897AF07`; the
     holder `2CA5A1CD` of the object the second side goes to; the **TaperAngle** item
     (null in 11); the holder of the object the first side goes to.
  9. **u32 t1, the first side's extent: 1 a distance (13236), 2 to an object (1583), 4
     all (331)**.
  10. A reference, the **Side1Offset** item (null unless t1 = 2); 8 bytes (zeros; other
      values in the second u32 of a few); **u32 t2, the second side's extent** (0 with one
      side, else 1 a distance, 2 to an object, 4 all); 6 bytes (zeros); a reference, the
      second side's taper item (the TaperAngle item again when symmetric, Side2TaperAngle
      for two sides; null for one side and in 29 older symmetric ones); a byte m0 (0; 1 in
      434 one-side extrudes and 3 symmetric ones: not explained); **u32 the symmetric
      measure** (below; 0 when not symmetric, a leftover 2 in 16 one-side extrudes); in
      class versions 7 and 8 only, **the thin wall** ("A thin extrude" below): 11 zero
      bytes when the extrude is not thin.
  11. u32 the number of profiles (1; 2, 3 and 10 seen), that many references to holders
      `2CA5A1CD`; then the body records and the rest ("After the header").
  Fields 10 and 11 do not parse so in 77 of the 15150 (most with b = 2 and t1 = 2; 17 with
  b = 1, t1 = 1 and 14 with b = 1, t1 = 2 of class version 8; 1 symmetric): not looked at.
- **A thin extrude** (the end of field 10; 43 of the 8221 extrudes of class versions 7 and
  8 in the files up to 40 MB, all of version 8):
  a byte **T, 1 when the extrude is thin**: a wall along its curves instead of the regions
  they bound; then for each side a **u32 W, where the wall lies by the curves**, and a
  reference, **the item of the wall's thickness** (roles `Side1WallThickness` and
  `Side2WallThickness`). With one side, and when symmetric, the second pair is 0 and null.
  With T = 0 all of it is zero. Both pairs are set in a thin extrude of two sides:
  `macro keyboard v2.f3z` (below) extrude 156162, W = 2 and 1 mm on each.
  - **The profile**: each holder `2CA5A1CD` names selections `5A1BF548`, one for each
    curve ("Single sketch curves" under "Which sketch"): the curves of one holder are one
    chain. The selection leads to a pick `E2CEFD18` whose last two u64
    are the sketch object and the curve's number. One more holder names the body
    selection `9716F783` and no curve: the bodies the extrude acts on. An extent to an
    object has its holder with `5662F619` as in any extrude. Seen: four holders of one
    line each (`110mm_y_alignment_spacer.f3d`, 1115), 53 curves in 6 holders (the metric
    wallets, 43513), 62 in 3 (the imperial wallets, 21553), one holder of 2 to 6 curves
    in the others.
  - **A profile of regions** (selections `4BD53E5A`): the wall runs along the outline of
    the regions together, not between two that touch. Two, both of component "led strip" of
    `github/jeevan8232__macrokeyboard/fusion360/macro keyboard v2.f3z`: 155508 (Extrude1, a
    new body, 1 mm, W = 0) with the wall inside the region gives the body of the file's step
    4 (1560 mm³); 156162 (Extrude4, a join of 4 mm to each side, three regions side by side
    in Sketch5, along parts of its lines) with the wall outside the three gives that of step
    7 (2819.44644 mm³, 5981.74493 mm²).
  - **W = 1 (25): half the thickness to each side of the curves.** Proven:
    `github/VoronDesign__Voron-Trident/CAD/native_assemblies/110mm_y_alignment_spacer.f3d`,
    extrude 1115 (a cut of 0.1 mm to an object): with the wall centred SolidCraft builds
    exactly the stored solid from the whole history, with the wall to either side volume
    and area differ. The others: `corner_ptfe_plate.f3d` 2251 (3 curves, symmetric,
    0.8 mm), `umbilical_mount_bottom.f3d` 1889 (4 curves, 2 mm),
    `umbilical_mount_front.f3d` 5863 (6, 2 mm), `ptfe_holder.f3d` 17353 (2, 1.4 mm),
    `ptfe_plate.f3d` 35302, `z_mount_rear.f3d` 14323 (0.4 mm), `front_idler.f3d` 10673,
    several of `ba_drive_units.f3d` (0.1 mm), all of that repository; `Powersports Water
    Pump` 21584 (a join, 0.125 in) and `3D Label` 8084 (a join, 0.1 in).
  - **W = 2 (4): the whole thickness to one side.** `z_carriage_rear.f3d` (the same
    folder), extrudes 121076 and 121181 (cuts of 2 mm along an arc, a line and an arc that
    bend the same way, of Sketch4 of component Z_Bed_Rear): set behind the
    body the file keeps of the step before, a wall on the convex side of the chain gives
    exactly the body kept of the step after; centred or on the concave side it does not.
    The other two: `ba_drive_units.f3d` 236948 and 364205 (6 curves, 0.8 mm).
  - **W = 0 (14): the whole thickness to the other side.** `z_chain_lower.f3d` (the same
    folder), extrude 26724 (a cut of 2 mm along a circle of two arcs): on the kept body of
    an earlier step (SolidCraft cannot cut the body of the step before: SMLib's check
    fails it) a wall inside the circle removes 98.404246 mm³ and adds 151.6358 mm² of
    area, the file's step 98.4042 mm³ and 151.6346 mm²; centred it removes 116.60, outside
    122.47. The wallets (`autodesk-learn-design-wallet-exercises-metric/Challenge/Wallet_Exercise
    Challenge_CAD.f3d`, extrude 43513 of component Top, a cut of 0.2 mm): the file's step
    removes 20.563703 mm³; on the body our history gives before it (one fillet of it is not
    built, 0.15 mm³ apart) a wall inside removes 20.5597, centred 21.1843, outside
    21.6980. Also `Wallet_mm.f3d` 10601 and the macro keyboard's (above).
  - Not known: what decides the side of W = 0 and of W = 2 for an open chain (the way
    the chain runs, or its shape: the one open chain proven bends one way and nothing in
    the corpus tells the two apart); walls that differ on the two sides (none seen); a thin extrude with a taper
    angle (none seen).
- **The named values** (field 1): each is s8 its name, s8 its type, and the value as
  the type lays it out; the header goes on behind the last as without them. All 40
  extrudes of the `.f3d` files that hold any (none is in a feature list; every other
  extrude has the count 0) read so, each to the fields 2 to 11 behind it; they are the
  extrudes a PCB design makes its board with. Sample walked: object 944 of `1487
  NeoMatrix 8x8.f3d` (`adafruit__Adafruit_CAD_Parts`), class version 6; object 320 of
  `6516 GP8403 I2C DAC.f3d` holds all three.
  - `SpecifiedColor`, type `EA46307F-1FD6-4B11-9C97-353B74F5E413` (40 of 40): four f32,
    red, green, blue and alpha from 0 to 1 ((251, 212, 169, 255)/255 in 29, (120, 110,
    70, 255)/255 in 11); `00`, u32 1, `00`; s16 `BA5EE55E-9982-449B-9D66-9F036540E140`;
    an empty s16; s16 `PrismOpaque`; an empty s16; f32 1.0. Everything but the four
    numbers is the same in all 40: the colour of the board's body, by its name. What
    the other fields are is not known (an appearance and its opacity, by the look).
  - `UserDefinedBodyName`, type `IntrinsicMetaTypeIString` (11): an s16, `Board` in all.
  - `PCBBoardExtrude`, type `IntrinsicMetaTypebool` (1, stream 8): one byte, 1.
  Two families hold them:
  - **The hole cut of a board** (29: streams 3, 4, 5, 7 and 8, class versions 5, 6 and
    8; all of `adafruit__Adafruit_CAD_Parts`, and the board of `Sesame-Micro.f3z`,
    `dorianborian__sesame-robot-micro`, reads the same): the colour alone; a cut, one
    side by a distance from the profile's plane ((a, b, c) = (2, 1, 2)), no body
    record. The board is Canvas, Sketch, an extrude named `Board` that makes the body
    (no named value), then a sketch and this cut, `Extrude2` in 25 of the 31 boards
    (`Extrude3` to `Extrude5` in 6: the board has more sketches and extrudes).
  - **The board of a design with `PCBExtrude` features** (11: stream 5, and 8 once): the
    colour and the body's name; a new body, (4, 1, 0), one body record; the extrude
    refers to one or two objects `94B9F77E` (`PCBExtrude`), which the others do not
    ("PCBExtrude and PCBHole").
  Not known: whether another feature class or another extrude can hold named values of
  other types. A value's length is its type's, so a type not seen cannot be stepped
  over.
- **a, the operation**: 4 = a new body (a body record `D26351F0` names the extrude in 4393
  of 4395), **1 = join, 2 = cut, 3 = intersect** (below, and as a
  revolve's is: "Revolve"). Over the 15193
  listed extrudes, without 859 that start from an object: 4: 3666, 1: 4560, 2: 6088, 3:
  20. Join and cut are settled by volume ("Checked by volume" below): in the
  designs of sketches and one-side distance extrudes whose profiles are read, the sum of
  profile area × distance with + for 4 and 1 and − for 2 is the stored volume in 12 of the
  16 files that hold a 1 or a 2 (9 different designs; 3 of them hold cuts, 5 cut extrudes),
  and with the signs of 1 and 2 swapped in none. Samples: `extrude tool v1.f3d` (4, 2, 1:
  235.619 − 90 + 3.534 = 149.153 cm³), design 14 of `edf9aa4b088a5212c9fc` (4, 1, 2, 2),
  design 29 of `4c2028a7ea375de7ae2f` (4, 1, 2, 2), design 4 of `946b88961450785ccaed`
  (4, 1). The `Boolean*` files of the gallery dataset hold only 4. 3: the smallest designs
  that hold one have 13 features and more (`DecorativeVase.f3d`, `Exercise11 Vase.f3d`,
  `Powersports Water Pump Assembly.f3d` 18299): no volume could decide it
  (`docs/TEST-FILES-WANTED.md`).
- **The distance's sign and the direction**: the body of a one-side extrude lies from the
  sketch plane to plane + distance × direction, the distance with its sign. Checked on the
  box of the stored body in the designs of one sketch and one new-body extrude: 13 of 13,
  and the direction is the sketch's normal (the placement's third column, or +Z with no
  placement) in all 13. A negative distance: design 4 of `946b88961450785ccaed` (−4 mm
  along +Z: the body is z −4 to 0; the join of 9 mm then z 0 to 9), design 7 of
  `33077559a6a90050cd05`. In the validated designs: new body d > 0 in 37, < 0 in 2; join
  d > 0 in 17, < 0 in 2; cut d < 0 in 5 of 5 (a cut made from a face of the body goes
  against the normal).
- **An extrude runs along its sketch's normal**, the third column of the sketch's frame
  `F47A46FB` (for a sketch of another component, turned by the holder's transform); the sign of the
  distance says the side. The direction of field 7 does not. (A sketch text has a normal of its own: "A
  sketch text".) Proved on the stored planes that
  carry the operation's tags, files up to 20 MB, one side by a distance (plane at plus the
  distance / at minus / at both, the other side being another body's or an earlier face's / at neither):

  | sketch and start | extrudes | + | − | both | neither |
  |---|---|---|---|---|---|
  | own sketch, from the profile's plane | 5263 | 5172 | 0 | 43 | 48 |
  | own sketch, from an offset (planes at offset and offset + distance) | 104 | 104 | 0 | 0 | 0 |
  | another component's, a transform that is not the identity | 274 | 273 | 0 | 1 | 0 |

  Of the first row the direction is not the normal in 542: the normal turned by the sketch's matrix
  in 523 (against the normal in 43 of them, off its axis in 480; all +), against the
  normal with no matrix in 2 (+), along neither in 17 (15 +: `Solar Panel` of
  `Roof+Mounted+Solar+Panel+Array+IND.f3d`, 20° off). In the last row the direction, turned by the
  transform, is the normal in all but 3 (extrudes that made their component, where it is so unturned; + too).
  Files with directions along neither, what they are then is not found: `front_idler.f3d` 31,
  `Halo Controller v137.f3d` 29, `FlangeCutter.f3z` 11, `Halo Assembly.f3z` 7, `PrintNC-V3.0.f3d`,
  `ROBOTIC ARM.f3z` and `RCM_f360_archive.f3z` 5 each; with a transform, 251763, 460569, 460697 and 473247 of
  `Halo Controller v137.f3d`, 2730416 of `PrintNC-V3.0.f3d`, 235665 of `MOD_JOINT.f3z`.
  Not measured so: two sides with such a direction, extents to an object (they end where the object is) and through all on
  one side with a direction that is not the normal (5 extrudes: whether P turns the normal or the
  direction there).
- **b, the sides**: 1 = one side, 2 = two sides (AgainstDistance or Side2Offset with
  Side2TaperAngle; design 7 of `a1509ac8f21d558b353d`, object 5470; "Two sides" below), 3 =
  symmetric (one AlongDistance, or the TaperAngle alone: symmetric through all, t1 = t2 =
  4; one angle for both sides: field 10 names the TaperAngle item again).
- **Two sides (b = 2): the first side ends at AlongDistance, the second at minus
  AgainstDistance**, both measured from the start along the sketch's normal and each
  with its own sign: a positive AgainstDistance goes against the direction, a negative one
  along it, so both ends may lie on one side of the start. Proved on the planes of the
  stored faces that carry the extrude's tags, in the files up to 30 MB: both ends found, by
  the signs of (along, against): (+, +) 44 and 26 more with equal lengths, (−, −) 19,
  (−, +) 41, (+, −) 20, a 0 on one of them 7. The second end never lay at plus
  AgainstDistance alone; in 9 the first end was not among the tagged planes (taken away
  later, by the look). Samples (the plane of the start is 0, mm): `handle_a_x2.f3d` 1881
  (4, 3 → 4 and −3), `chain_anchor_generic.f3d` 787 (4.15, 1.85), `Design 19 v1.f3d` 583
  (−120, −180 → −120 and 180), `Monitor_5-Zoll.f3d` 3329 (−2, 1 → −2 and −1), 3414 (1, −6 →
  1 and 6), 19458 (0, 10 → −10 and 0), 62229 (0, −2 → 0 and 2).
  Checked by the solids of whole histories: `Advance Design 1 v1.f3d` (2447), `3-4 Sample
  File.f3d` (677), the rotor of `HapCompass.f3z`, the 500 mm profile of `New assembly.f3z`,
  the header pins of `Air_Quality_Sensor_Assembly.f3z`.
  (t1, t2) of 460 two-sided extrudes in 147 designs (copies in archives counted): (1, 1)
  384, (2, 2) 31, (4, 4) 18, (1, 2) 13, (2, 1) 11, (1, 4) 2, (4, 1) 1. Through all on both
  sides has no distance item and cuts to both sides: `x_carriage_pivot_block.f3d` 1315
  (its stored solid is symmetric about the sketch; a cut to one side leaves 86.532 mm³ too
  much). Not proved: (1, 4) and (4, 1), and which side P = 1 turns when one of the two goes
  through all.
- **The taper angles** (TaperAngle of the first side or of both when symmetric,
  Side2TaperAngle of the second; parameters in radians, as typed in degrees): **a positive
  angle widens the profile away from the start the way the side runs, a negative one
  narrows it**, also when the distance is negative (the angle follows the way the side
  runs, not the direction). Proved on the stored side faces of joins and new bodies, whose
  outward normal has the part −sin(angle) along the way the side runs: 13 joins with d > 0
  and a negative angle, 2 new bodies with d < 0 and a negative one, 2 with d > 0 and a
  positive one (one of them `Front_Cover_OV5648_120DEG_AF v13.f3d` 391, 10 deg). Of cuts some show
  both signs under one extrude's tags: not explained. Checked by the solids of whole
  histories: a join of 2 mm and two cuts with 10 deg in that file, and a cut through all
  with −45 deg in `[a]_z_drive_baseplate_a_x2.f3d` (930). 182 extrudes of one side or
  symmetric in 64 designs are tapered, 4 of them through all, 1 symmetric (−2 deg:
  `Dial Caliper Case.f3d` 421, which no built history checks). Two sides with an angle that is not 0:
  `Monitor_5-Zoll.f3d` 5118 (0, 20 deg) and 25769 (30, −30), `vz200.f3d` 59332 and 59401
  (0, −20). That the second angle is the second side's is by its name and place only: no
  built history and no face measured proves it.
- **Symmetric (b = 3): the distance is the whole length or the half, the measure of field
  10 says which**: **1 = the distance is the whole length** (plane ± d/2), **2 = the
  distance is each side's** (plane ± d, the body 2·d long); 1 in 163, 2 in 276. Checked on
  the stored box of designs with one extrude: 1 → the box is d long in 5 of 5 (design 3 of
  `43c180f4a9531a95f395`, d 79 mm; `Railstops_x6`, `mini12864_spacer`, designs 7 and 103 of
  `fc149a5a...`), 2 → 2·d in 5 of 5 (`probe_retainer_bracket`,
  `rail_installation_guide_center_x2`, `Design 10 v1.f3d`, `exhaust_filter_mount_x2`,
  `belt_clamp_x2`); class version 5 with 1 → d in 4 of 4 (`7-2`, `7-3`, `7-4 Example
  File`, `6-9 example file`). Checked by the solids of whole histories: 1 in design 3 of
  `43c180f4a9531a95f395` and in `wheel_aligment_arm_left_20mm_offset.f3d` (object 817, with
  a start offset: 4 mm in all about the plane 7 mm off the sketch), 2 in design 6 of
  `cdd00e3067bc49fe6fc5` (object 653, 15 mm each side).
- **c is not the extent's kind**; t1 is. (b, c, t1) over the listed extrudes: (1, 2, 1)
  12413, (1, 1, 2) 1248, (3, 2, 1) 424, (2, 0, 1) 379, (1, 0, 4) 282, (1, 0, 2) 168,
  (1, 2, 2) 125, (2, 1, 2) 33, (3, 0, 4) 29, (2, 1, 1) 20, (2, 0, 4) 19, (2, 0, 2) 8,
  (1, 1, 4) 1, (2, 2, 2) 1. c = 2 goes with a first side by a distance in all but 126,
  0 and 1 with the other extents and with two sides; what it says beside t1 is not
  found.
- **Start offset (start = 1)**: the extrude starts at the profile's plane moved by the
  ProfileOffset **along the sketch's normal, the offset with its sign**, and runs
  from there by its distance with its sign (a symmetric one lies about that moved plane).
  Read off the stored solid of design 37 of `be3fb4177f31d1bea2e2` (a pulley: sketch
  normal and direction +Y, offset 7.5 mm, distance 1 mm: its second flange is the stored
  faces at y 7.5 and y 8.5). Checked by the solids of whole histories: offset 2 mm with distance 3 mm, a join (design 3 of
  `21f736adf7a654743a23` = 3 of `789231a1d7ed7ab35a3f`); offset 25 mm with distance
  −2.2 mm, a cut (`wheel_aligment_arm_left_20mm_offset.f3d` object 610); offset −15 mm
  with distance 4 mm, a cut (`Pin_height_adjuster.f3d` object 2746); offset 0 with −40 mm
  (design 1 of `cdd00e3067bc49fe6fc5`). On the
  stored planes 104 of 104 so, 3 of them with a direction that is not the normal ("An
  extrude runs along its sketch's normal").
- **Through all (t1 = 4)**: no distance item; cuts in all but 1 of the 331. One side: **P
  = 1 → against the direction of field 7, P = 0 → along it, unless the faces it made say
  otherwise** (from its start faces, tag `(1, op)`, to its end faces, `(2, op)`). Checked by where the
  design's stored solids lie from the sketch's plane along that direction, on 95 such
  extrudes of the smallest designs: where all material lies on one side of the plane, P =
  1 has it against the direction in 14 of 14 (`Design 2 v1.f3d` object 694: −146 to 0 mm;
  `Tweezers.f3d` 787; `bowen_retainer`, `pcb_din_clip_x3`, `z_joint_lower_x4`), P = 0
  along it in 7 of 8 (`Soft Jaw.f3d` object 438: 0 to 25.4 mm; designs 45 and 76 of
  `d1d000b9f9f6258756fb`; `SINGLE Encoder.f3d` 10228); the one other
  (`rear_vertext_upper_brace.f3d` object 5715, P = 0, material −44 to 0) is not
  explained (features after it may have taken the material away). Of the 89 through all on
  one side whose blobs keep both kinds of face, 85 run as P says and 4 against it, each as its
  faces show: Extrude4 of `Anchor` in `door_hinge_x4.f3d` (object 6388, P = 0, direction (0, 1,
  0); along it there is no material), Extrude8 of `z_motor_mount_a_x2.f3d`, Extrude3 of
  `VacuumCleanerNozzle.f3d`, Extrude18 of `C01_2_base_snapshot.f3d`. What else in the header
  says it is not found. An extrude by a distance never disagrees with its sign (about 2500
  with both faces). Checked by the solids
  of a whole history: `Design 2 v1.f3d` (P = 1; written along the direction SolidCraft's
  cut removes nothing). Symmetric through all (29, P = 0 in all): no history checked.
- **To an object (t1 = 2)** and **from an object (start = 2)**: the holder `2CA5A1CD`
  names one selection, of a face `5662F619` in most ("The face a selection names" says
  which face and where it lies). The extrude holds no resulting length (object 508 of
  design 13 of `c548c7cd1103f0e1a0e4`, walked byte by byte: the Side1Offset item
  `0.00 mm` is its only length).
  - **From an object** has a ProfileOffset item as a start offset has (0 in most): the
    start is that far from the face, along the face's outward normal ("Offsets from a face"
    below). Its AlongDistance counts from the face along the direction, as from the
    profile's plane. Proved by the solids: `Design 22 v1.f3d` (Ahmedshaikh77), sketch in
    the plane y = 0, direction +y: extrude 1334 from the face in y = −50 mm by 10 mm
    makes the stored body in y from −50 to −40 (20000 mm³); 1392 from the face in y = 50
    by −10 mm the one in y from 40 to 50; 1442 from the face in z = −15 by 12 mm is
    joined. The whole history gives the five stored solids exactly. `BFO9000-Case v4.f3d`
    object 4967 (cut from the face in z = 15 mm by `-Height + 2 mm`): exact too.
  - **To an object** has a Side1Offset item: the extrude ends that far from the face, along
    the face's outward normal (below). `Soft Jaw.f3d` object 494, sketch in y = 0, face in
    y = 25.4 mm facing +y, Side1Offset −0.475 in: a cut from 0 to 13.335 mm gives the stored
    centre of mass to 1e-7 mm and the volume to 0.09 of 182647 mm³ (the rest is its
    chamfer). The face's place says the side; the byte P adds nothing. The end is at the
    face also with a start offset, which counts along the sketch's normal as always: in 25
    of 25 with an offset other than 0 the stored planes are the offset one and the face's
    (`BKHM12_BF12_Risers.f3d` 39285: offset −1, face at −20, planes −1 and −20).
  - **A start whose object is gone** (start = 2, the start object's reference null) is the
    profile's own plane; its ProfileOffset counts along the sketch's normal as a start
    offset's does. The stored start planes lie there in 7 of 7: `PrintNC V4 Metalcutter
    V4.0.39-B1.f3d` 223469 and 253973 (offset −150, planes −150 and −142.5), `prop_v1.f3d`
    29520, `prop_v2.f3d` 23370, `HapCompass.f3z` 1145 (offset −7), `Top_Assembly_112926.f3z`
    76487 and 98139. With a face as its profile: `CUBIC TORCH v11.f3d` 7082, 7198, 7335.
    Checked by the solids of a whole history: `Rotor Body` of `HapCompass.f3z` (also as
    `Rotor_to_print` and `Rotor_bare_pulley`).
  - **The faces it made lie at its start and its end**, the offset counted in: those with the
    code 1 of its operation at the start, those with 2 at the end. Of the extrudes of one side
    whose object is read, files up to 25 MB, whose faces of that code lie in one plane, 257 of
    257 starts and 656 of 656 ends are the object's plane at the offset (of 4 more ends, in
    several planes, one of them is). Of two sides 1 start of 2 is another plane
    (`Annelise.f3z` 51226). So they tell a start or an end whose object is not read or is a
    body: `prop_v1.f3d` 3735 (to a body, −11.4783), `Carrot_Patch_V1.1 2.5kg version.f3d` 6294
    (−20), `Main.f3z` 58974 (−15.205). An end at a body with several, curved or slanted faces
    has them all: `Annelise.f3z` 61300, `Monitor_5-Zoll` 64622, 13178 of a 3D label (2.54,
    5.08 and a slant).
  - **To a face that runs along the extrude**: the object can be a face the extrude never
    crosses. Its side faces then show the end: their straight edges along the extrude that begin
    in the start plane. `Voron2_Bed.f3d` Extrude2 (1096), a cut from y = −152.4 along +y to the
    counterbore's floor z = −3: all four end at y = −149.4, the hole's axis. Its twin Extrude3
    from y = 152.4 goes to the counterbore's wall, a cylinder of radius 3.25 about the axis in y =
    149.4, with a profile 6.5 wide that only touches it: they end at 149.4. With 3 mm for both the
    history gives the stored solid exactly.
  - **To a body** (`body_recipe_data`): the end lies on every face of the body that the profile
    meets. `Top_Assembly_112926.f3z` Extrude12 (74577): end faces in z = 87 and z = 17 and on a
    cylinder of radius 172. `3D Label_CAM.f3d` Extrude8 (13178, a join; steps 15 and 16): the two
    circles of radius 4.445 of Sketch6 at (±56.515, ±15.24) with the slivers between circle and corner,
    from z = 7.62 down to the label's floor z = 2.54. As an extrude of 5.08 mm it is the stored step
    (29411.96 mm³, 322 faces), and both holes on it step 17 (29204.48 mm³, 326 faces). The body it names and the one
    Emboss1 (8183) sinks its text into are the lump the join Extrude3 left of several bodies; its
    record is one of the extrude of letters. The faces Extrude8 made (operations 386 to 388) tell its end:
    start faces (tag "1") all in z = 7.62; end faces (tag "2") in z = 2.54 looking on along the
    extrude, in z = 5.08 looking back (on the body) and a wall along the extrude, at the text. The
    farthest plane that looks on is where it ends. RemoveBody-Body1 (14772) then takes the first
    extrude's own body away.
  - **Two sides, both to a curved face**: each side ends on its own face, its offset along that
    face's outward normal. `Shifter_Cover_single.f3d` Extrude9 (18860): to two cylinders of radius
    5, −0.9 each; its end faces are cylinders of radius 5.9 on the axes y = ±12.3, z = 6.846.
    The cut takes 100.862 mm³, as the step the file keeps of it does.
  - **To a face and the faces beside it** (open): `Shifter_Cover_single.f3d` Extrude10 (18935), a
    cut from z = 6.5 to a cylinder of radius 4 with 0.9, has end faces on three cylinders of
    radius 4.9 (axes y = ±7.943, z = 14.448 and x = 8.376, z = 14.477) and in the plane z = 9.6: the
    picked face and those beside it, each 0.9 off. Its object names the one face. Nothing found says so: P
    is 0, the 8 bytes behind the Side1Offset item and m0 are zeros, as in extrudes that end on
    their one face (14436, 17945). The profile here is wider than the picked face. Looked at
    in this one sample.
  - **A start on a slanted face**: the extrude starts in the face's plane and ends in that plane
    moved along the extrude, as on a curved face (next). `Mount` of `EnderWire-Open-Initial.f3z`
    Extrude12 (9328): written so it is the file's step to the last digit kept. `Dial Caliper Case`
    `Dial Caliper Box v10` starts one so too (the component keeps no body to compare with).
  - **The picked face can be gone while the end it made is not**: `CW2 Chain Anchor 3 Hole SW Short v0`
    of `EnderWire-Open-Initial.f3z` Extrude8 (3944, a join of a face, direction +z, ended below
    it: P = 1) goes to a face with the tags 19 [-300, -358, -350]; no blob has a face with just
    these. Faces with 19 and more operations, and the end faces with its own 2 [359], lie in one
    slanted plane, normal (0.0848, 0.2909, -0.9530).
  - **A start on a curved face** (10 looked at, all with ProfileOffset 0): the extrude has no taper
    angle item, and its end is the start's surface moved along the extrude, not one at a
    distance from it: `Tire.f3d` 486 from a cylinder of radius 50 by 3.5 mm ends at x =
    −14.036 in y = −51.489 (√(50² − x²) + 3.5). Others: `WonderWomanTiara.f3d` 711 to 3592
    (8), `BiomechanicalLegProsthesisWithSocket.f3d` 20040. A pattern of it moves the finished
    tooth: every copy of `Tire.f3d` C-Pattern1 (602) ends on the cylinder turned with it, 53.48 mm
    from the axis after Fillet1. Not written (`REFUSALS.md`).
  - **Offsets from a face count along its outward normal**, whichever way the extrude runs
    and the sketch faces: positive away from the material the face bounds. The outward
    normal is the kept face's ("Which copy is the picked face": the surface's normal, turned
    when the face record is reversed). Measured on the stored planes that carry the extrude's
    operations, as places along the sketch's normal in mm, all extrudes with an offset other
    than 0 from a planar face parallel to the sketch, files up to 20 MB:

    | | outward | against it | along the sketch's normal | no stored plane |
    |---|---|---|---|---|
    | start, ProfileOffset (13 files) | 22 of 22 | 0 | 8 | 0 |
    | first side's end, Side1Offset (28 files) | 88 of 88 | 1 | 55 | 0 |
    | second side's end, Side2Offset (2 files) | 2 of 2 | 0 | 1 | 0 |

    "The way it runs" is refuted by the 15 of 30 looked at one by one where that is not the
    outward side. `BKHM12_BF12_Risers.f3d` 37694: start face at −30 facing down, offset −1,
    distance 20: planes at −29 and −9. A curved face the same, the surface itself moved:
    `Powersports Water Pump Assembly.f3d` Extrude4 cuts down to a cylinder of 762 mm that
    faces up, offset −0.508: a stored cylinder of 761.492 mm on the same axis carries its
    operations; Extrude5 runs up to that one with −3.175: 758.317. `ba_pulley_align_Tool.f3d` 2493: from the face at
    7.50014 facing up with 0.1 to the face at 14.50014 facing down with 0.1: planes at
    7.6001 and 14.4001. `vz200.f3d` 77743, two sides from the face at −3 facing down with
    6.43, along −2.29, against 0: planes at −9.43 and −11.72.
  - **Two sides, to an object**: each side has its own extent, object and offset: the first
    `to_object` and Side1Offset, the second the holder and the item of its own (Side2Offset:
    behind the second side's extent, one byte 0, then the item's reference, four bytes, the
    second taper's item). An end by a distance lies where it does without an object: along at
    start + AlongDistance, against at start − AgainstDistance along the sketch's normal.
    `Parametric Cable Drag Chain.f3d` 24242: faces at 5.3 and −5.3, facing each other, 0.6
    both: planes at 4.7 and −4.7. `Annelise.f3z` 51163: along −3, second side to the face at
    6: planes at −3 and 6. `Four Button Module.f3d` 3540: P = 1, to the face at −5.115 facing
    up with 0.4, against −1.5: planes at −4.715 and 1.5. Of 34 such extrudes 16 have both
    ends on stored planes, 5 of them with P = 1, which so changes nothing. To an object with
    the other side through all: none seen.
  - **The first of two sides whose object is gone** (its reference null) ends where its faces are.
    `deck_panel_rear_right_silverpsu-meanwellpsu v9` of `Prusawire.2026.R1_Modeled_Belts.f3z`
    Extrude1 (873), from the face in z = 34.5, the second side to the face in z = 37.5: the end faces
    with its first operation (2 [17400]) lie in z = 34.5, those with its second (2 [17401]) in z = 37.5.
    So each side has an operation of its own here, in order, and this first side adds nothing;
    written so the extrude is the file's step 3. Seen in this one sample.
  - **An object that is a plane**: the selection `5A1BF548` with a frame `CC54ECAD`, as a
    Mirror's ("Mirror", "The plane"): an origin plane `8D424E29` or a construction plane. The
    extrude's stored plane lies in it in 5 of 5 (`the-circuit-graver-ii v42.f3z` 120285,
    152567 and 458, `prop_v2.f3d` 55307 and 55510). Which way an offset from it counts was not
    seen (0 in all).
  - **An object that is a point** ("The point a selection names"), a sketch's (`5A1BF548`
    without a frame) or a body's vertex: the extrude starts or ends in the plane through the
    point parallel to its sketch. Histories with such extrudes that give exactly the stored
    solids: `EnderWire-Open-Initial.f3z` `Pin`, `Ceramic Body`, `Bushing`, `FR4 Bracket`,
    `Mask`, `Clamp Block`, `Probe Dock`, `Bearing Block`, `Y Tensioner` (sketch points and
    vertices); `PrintNC-V3.0.f3d` `BF12 Block`, `BF15 Mount` and their copies, `Parametric
    Cable Drag Chain.f3d` `End Inner` (vertices).
    **An offset from a point counts along the sketch's normal** whichever way the extrude
    runs, for a start and for the first side's end; **for the second side's end against it**.
    The stored planes in 8 of 8 that tell (the other way in none): `EnderWire` `Cover`
    Extrude1 (start), `Left Skirt` Extrude6 (start at 400 with −3, a distance against the normal: 397), `Pivot Arm`
    Extrude1 (first side to −21 with 1, second to 21 with 1: −20 and 20) and Extrude12 (P = 1),
    `Servo Box` Extrude27 and Extrude28 (P = 1), `PrintNC-V3.0.f3d` `BK12 Block (1)` Extrude5
    (P = 1).
  - **One of two sides may go to the plane it starts in**: it adds nothing, the other side is
    the extrude. `PrintNC V4 Metalcutter V4.0.39-B1.f3d` 117789 (a cut, both sides to faces, the
    first in the sketch's plane): `XRollers`, 31 features, gives the stored solid.
  - **Symmetric from an object** (start = 2 with three sides): its distance lies about the
    object's plane. `EnderWire` `B Motor Mount` Extrude17: 2.8 mm from −16.6, planes at −18.0
    and −15.2; with `XZ Block Left` Extrude19 the two bodies are 1.8 and 0.02 mm³ off the
    stored ones (SolidCraft refuses two of the fillets), without it 60 and 39, with it to one
    side 6.6 and 0.02. Symmetric to an object: not seen.
- **Roles of an extrude's parameters**, over all: AlongDistance + TaperAngle 12793;
  Side1Offset + TaperAngle 1306 (an extent to an object, with an offset); AlongDistance +
  ProfileOffset + TaperAngle 952 (start offset); AgainstDistance + AlongDistance +
  Side2TaperAngle + TaperAngle 389; TaperAngle alone 271 (through all);
  ProfileOffset + Side1Offset 259; Side1WallThickness in a thin extrude.
- **How often, over the 15150 listed extrudes** (extrudes, designs that hold one; 1080
  designs hold an extrude): one side by a distance from the profile's plane, no taper
  11443, 1022; to an object 1028, 216; from an object 654, 160; symmetric 409, 197; two
  sides 397, 124; through all 347, 149; start offset 274, 135; taper 131, 55; to an
  object from an object 121, 52; to an object with a start offset 77, 48; all from an
  object 75, 29; two sides to an object 52, 33; symmetric through all 29, 28; all with a
  start offset 24, 18; symmetric with a start offset 6, 5.
- **After the header**: the list of the holders of its profile, the lists of the bodies
  it makes, uses up and acts on ("The bodies an extrude or a revolve acts on"), an s16
  GUID, three bytes 0, the list of its parts, the name, states and times. An extrude that
  makes several bodies has one body record for each (`out/fusion-extracted/968bf7af111cbf3b6328/46.f3d`:
  Extrusion1, records 251 and 327); "Which record is which lump" says which is which.
- **Profile**: `2CA5A1CD` → the selection `4BD53E5A` → the pieces `0D57BD2F`. `5662F619`
  (2211) stands in for or beside it when the profile is not sketch curves (faces): "A
  profile of faces" below. The extrude names the holders of its start
  object and of the objects its two sides go to in its header; a holder of faces that is
  none of these is the profile's. An extrude that changes bodies has one more holder, of
  selections of bodies `9716F783` ("The bodies an extrude or a revolve acts on"): not a
  profile.
  - **Which sketch**: the selection holds, after its GUID text, an s16 of digits (the
    sketch's id text, `1_198`): the number after the `_` is the object id of the sketch
    `44A64366`. The curves a piece names are those whose last reference is that sketch
    (a `crv_primary_id` is unique in a sketch only).
  - **What that sketch is**, when it is not one a sketch feature of the extrude's own
    component made before it (781 of the 15392 components with solids of the corpus have
    such an extrude, 48 files have one with nothing else unread; a component can show
    several cases, counted as components with nothing else unread (files) / with more):
    - **A sketch of another component**, 167 (44) / 453: the sketch `44A64366` is that of
      a sketch feature `8DA771B7` which stands earlier in the feature list and in another
      component's item list; the extrude stands in its own component's. The sketch is
      stored once. Smallest: `github/AutodeskAILab__Fusion360GalleryDataset/tools/testdata/common/BooleanIntersectSeparate.f3d`
      (root: sketch feature 177 of sketch 172, extrude 305; then CreateComponent
      `54F9ACE8` 402; extrude 457 of the component 344 "Tool" with pieces 470 of the
      sketch 172); the four other `Boolean*.f3d` of that folder,
      `github/Ahmedshaikh77__Fusion-360/Robot/ArmBot v1.f3d`,
      `…/Advance Desing/Angular Transmitter Mechanism v0.f3d` (the using component has
      two occurrences, one at the identity, one moved),
      `github/MDMUZAMMIL-19__Fusion-360-CAD-ECAD/Starting Fusion360/motor design/Motor design v3.f3d`
      (sketches of a nested component). Where the sketch stands for the extrude's
      component is told by the holder's transform (below).
      In 10 components (1 / 9) the sketch's feature does not stand before the extrude in
      the feature list: in `…/Fusion Electronics/Fusion with Eagle/Tutorial_4/tutorial4 v1.f3d` the
      extrude 279 of the component "Board" 215 is in the timeline only, not in the
      feature list, and its sketch 175 is of the root's sketch feature 180.
      **The holder's transform.** Behind its list of selections and two references to
      `2E3AC990` a holder `2CA5A1CD` has a reference to a **`2DF7DA30`**, or a null: a rigid
      transform, 24 bytes for the identity, 152 with a matrix by rows at 22 (lengths in cm).
      It takes the coordinates of the component that has the named object to those of the
      component that has the feature, **as the two stood when the feature was made**. Counted
      over the corpus:
      - Proved: it is the identity in every holder of a component's own sketch (over 10300).
        Of the holders of another component's sketch whose transform is not the identity,
        it equals what the stored placements of the two components give in about 95 and
        not in about 410, whose components were moved later: the placements the file stores
        cannot stand in for it.
      - Proved by hand: **the sketch's plane in the using component is the transform times
        the sketch's frame `F47A46FB`**. `Micro Class Drone.f3d`, component `Board` 26146
        (transform a quarter turn about x and z 0.07 cm): extrudes 26236, 34189 and 41432
        built so have their stored bodies' box and centre (29.0003 × 29.0003 × 0.7; x
        2.9517 to 7.9517, y 7.1588 to 12.1588, z −1 to 0; x −8.0326 to −5.0326, y −6.8099
        to −5.3099, z 0.7 to 1.7 mm; small fillets and cuts of later features apart).
        Revolve 12004 of `Fixing` 11955 in `Roof+Mounted+Solar+Panel+Array+IND.f3d` (transform
        (−2, −2.5, 0)): x and z of the stored cylinder and sphere fit, y after the Move
        12255 behind it.
      - **The direction** in the extrude's header is mostly in the coordinates of the sketch's
        component (turned by the transform it is the normal of that plane in about 470 extrudes),
        in seven the plane's normal unturned, in a few neither. Whichever, the
        extrude runs along the plane's normal ("An extrude runs along its sketch's normal").
      - The holders of a revolve's axis, of faces and of bodies have the transform too
        (`Fixing`: axis holder 12341 and profile holder 12328 the same one), and so has the
        placement of a Box or Cylinder ("Box and Cylinder").
      - **A face that is a profile** is kept in the coordinates of the component whose body
        it is, and the transform of the holder that names it (the face has no
        frame) takes it to the extrude's. `PrintNC-V3.0.f3d`, `WasteBoard`, Extrude3 1323296
        (holder 1323304, transform 65.48 mm along −y): the kept face (`BREP.989a8bfc`,
        record 2; 591 357 mm², the volume the 1 mm cut takes) lies at y −476 to 494; drawn
        there the body has the stored volume, area and box and its centre of mass 3.13 mm off
        in y, which is what 65.48 mm of the cut make. The other holders of the profile name nothing
        and have the identity. Turned ones hold too: `Air_Quality_Sensor_Assembly.f3z`, `Components` 14436
        (Extrudes 14497 and 15349, a quarter turn about z either way) and `LEDs` 27755 (27816)
        give the stored solids.
      - No component takes one sketch by two different transforms.
      - Open: the null, in about 45 holders of other components' sketches (`Al-rail bracket Z`
        38494 of `CNC-Router v34.f3z`, `Encoder terminal` 67863 of `macro keyboard v2.f3z`).
    - **An extrude keeps the faces it made**, not only one of a text: a model blob holds the
      extrude's own body (of a cut its tool) as it was before the join or cut, tagged with the
      extrude's operations alone: `(1, op)` the start faces, `(2, op)` the end faces, a number
      from 3 on for each side face, twice where a wall stands in two pieces. So the profile's
      outline is there where the picked face is stored nowhere or the sketch is not in the file. Seen in all
      11 looked at: `Duct_Printed_Mount_Adapter.f3d` 203 (5 mm along −z from z 423.85; sides
      19 to 24, 23 and 24 twice), `case bottom - F3Z.f3z` 3008, `xy_joints.f3d` 35750 and
      `Main.f3z` 56352 (cuts to an object), `ROBOTIC ARM.f3z` 113708, `BH SB3 spinbike
      +Insert v3.f3d` 3901 (158 faces, splines), `SINGLE Encoder.f3d` 2629 (a cut through
      all), `New assembly.f3z` 675, `butane torch v2.f3z` 631. A symmetric extrude's start
      faces lie half its length from the profile's plane (`Splad v25.f3z` 12749: starts at y 7.5, ends
      at 11.5), and each of its side faces has a tag for either half, one number with two operations:
      `[("14", [367]), ("14", [368])]`. A side face that lies on another feature's has that one's
      tag too (`side_skirt_a_300_x2.f3d` 6847). A blob can hold the body twice, whole and with
      later cuts (`robotic arm shoulder_BASE.f3d` 4070: two start faces, 17 edges, 8 side
      numbers). `RCM_f360_archive.f3z` 950: two designs with the same object number, and in one of
      them two blobs whose bodies stand 0.04 mm apart.
    - **A sketch text**, 3 (3) / 177: the holder names no `4BD53E5A` but a selection
      **`92F9A5F4`**: a GUID text, an s16 of digits that is the sketch's object id
      (`1622`), a reference to a name `90055C05` whose u64 at 21 is the object id of the
      sketch's text entity, **`E0618268`** or the older **`F0B1AFA3`** (below); a holder has
      one such selection for each text. No pieces object: the design stream holds no
      outline. The other reference of the selection, `C46D3EEB`, holds two GUID texts and no
      geometry (190 bytes, 2550 of the sample); the text entity refers only to `D91D429C`
      (133 bytes) and to its sketch (its last reference); what else refers to it is one
      `8B369926` (180 bytes, with four `16DEFC4D`). Sample
      `github/EtteGit__EnragedRabbitProject/usermods/Reprack_CP_Spool_Mount/ERCF Reprack Mount.f3d`:
      extrude 1710, holder 1718, selection 1721, name 1724, text 1693 of the sketch 1622
      (Sketch6, feature 1626).
      - **The outline stands in the design's `.smb` model blob**, which keeps the extrude's own
        body as it was before it was joined or cut. Its faces are tagged with the extrude's
        operation: `(1, op)` the start faces, one for each region of the text (an `i` has
        two, the hole of an `o` is a second loop of its face), `(2, op)` the end faces,
        `(3, op)`, `(4, op)` ... one side face for each curve of the outline. So the edges of
        the start faces are the outline, in the sketch's plane: lines, splines, circles and
        arcs; the file keeps some splines only nearly (to 0.00005 and 0.0002 mm, the plates of
        `PrintNC V4 Metalcutter V4.0.39-B3.f3d`). A body is whole when the start faces have as many edges as there are side numbers
        and nothing is missing. The numbers run without a gap, the last being the count + 2;
        or they have gaps, which come from an earlier wording of the text (the extrude
        numbers new curves on and does not use old numbers again): then the regions are at
        least as many as the text's characters that are not blank. Seen: `11.23 ml` 7 regions,
        `OUT GND V+` with `GND V+ V-` 15, `Autodesk Education Racing Team` 29 for 27,
        `Arduino Uno` 11 for 10; gaps with every character there: 239 sides with the last
        number 409 and 17 regions for 17 characters (`macro keyboard v2.f3z`), 93 with 108 and
        5 for 5 (`TinyEngineer.f3d`). `PrintNC` with `V4` has 2 regions for 9 characters: a
        blob that keeps a part only.
      - Faces that look like start faces and are none of the outline: a **copy** a later
        pattern, Move or Mirror made has that one's operation behind the extrude's in the same
        tag (`(1, 1489, 1502)`, `Micro Class Drone.f3d`); a face that **grew together** with
        faces of other features has a tag of each (`TinyEngineerLcdCabinet.f3d`
        `CabinetEmblem`, `3D Label.f3d`: up to nine tags on a start face). Without them the
        counts fit: 36 curves and 36 sides, 162 and 162.
      - Side faces can stand in two pieces with one number, start faces can be cut by the body
        they were joined with, and two blobs can hold the extrude in two places
        (`Case_Revision` `Logo (1)`): then the counts do not fit or the outlines differ.
      - **Texts in several planes under one symmetric extrude**: the four idler blocks of
        `Prusawire.2026.R1_Modeled_Belts.f3z` (designs 38, 74, 147, 156), a text on either end of the
        block, one cut. Each start face lies nearest to its own text's plane, all moved the same way
        and as far (0.2 mm, half the cut), and the side faces of both texts have one series of
        numbers. As in every symmetric extrude a side face has one number with both operations, a
        tag for each; the start faces have the one operation, the end faces the other. An edge that is
        cut in two gives two side faces of one number and is two edges of the start face: then the
        edges are as many as the side faces, not as the numbers.
      - **Fonts**: the entity names the font and holds no outline, so a text drawn anew follows the
        font installed where it is drawn. The outline Fusion drew is there only as edges of faces.
      - Regions of sketch curves taken beside a text make faces with the same tags in one
        series of numbers: nothing found tells the text's faces from theirs.
      - **A text has a front of its own, and its extrude runs along that one's normal**, not
        along the sketch's: the distance with its sign counts so. The way from the start faces
        to the end faces is with the sketch's normal in 150 texts and against it in 90, all in
        the six `PrintNC V4` files (`Y 2010 Nut Plate` of `PrintNC V4 Metalcutter V4.0.39-B3.f3d`:
        extrude 2729102, a cut of +0.4 mm from the face at y = 7.5 ends at 7.1, the sketch's
        normal is +Y). One sketch can hold both (398505: text 2645174 with, 406106 and twelve more
        against). The four lines of the text's box say it: the first four references of the
        `8B369926` that names the text, class `16DEFC4D`, a line like `DCA267ED`, whose last three f64
        are the normal (0, 0, 1) for a text with the sketch's normal and (0, 0, −1) against it: 207 of
        207. Texts of the older class and ten others have no such box; all of them run with the normal. The direction
        in the extrude's header is no proof: −1 in all 90, but also in one cut that runs with the normal
        (`Air_Quality_Sensor_Assembly.f3z` 105981), and at right angles in three.
      - **The text entity**, class `E0618268` (attributes `tex_tag`, `txt_tag_base`; 278 read),
        behind the attributes: 25 bytes; the font's name (u32 count, UTF-16: `Impact`, `Arial`,
        `Segoe UI Black`, ...); u8 0; f64 height in cm (0.08 to 17.5); a reference, u8 0 for
        none or u8 1, u64, u16 (one early file has no such field: `Closed_Exhaust_Plate_MM.f3d`
        29551); u32 alignment 1 (54), 2 (12) or 3 (202); three bytes, mostly 0 (`010000` in 6,
        `000100` in 3); the text (u32 count, UTF-16, with its line breaks). Which side an
        alignment names and what the flags say is open: the outline does not need them.
      - The older class `F0B1AFA3` (75 read), behind the attributes: 29 bytes; the font's name;
        f64 height; u16 0; f64 x, f64 y, f64 0 (the text's place in the sketch); u8 1, u16 0;
        the text. Two have no attribute to count from: `Halo Assembly.f3z` 73180 and
        `Air_Quality_Sensor_Assembly` 105812.
    - **Single sketch curves**, 0 / 34: the holders name selections **`5A1BF548`** (the
      class of a plane selection), one for each curve: two GUID texts, references to
      `E2CEFD18`, to a copy of the curve (`50AEE8B4` with three points `CB4F4CC2`; a
      NURBS `2319971D` with knots, weights and points), to `5FBE538E` and to a record
      `6CCF41D5` that names the sketch feature. No region: an open curve swept to a
      surface (`autodesk-learn-designs/Turbine.f3d`, extrude 347, selection 716,
      followed by Thicken) or to a thin wall
      (`github/VoronDesign__Voron-Trident/CAD/native_assemblies/110mm_y_alignment_spacer.f3d`,
      extrude 1115 with four such holders 1126 to 1147); the header's byte T says which
      ("Extrude", "A thin extrude").
    - **A sketch without a sketch feature**, 13 (2) / 39, 21 files: the sketch object is
      there, no `8DA771B7` names it; it was drawn inside a base feature ("A sketch drawn
      inside a base feature"). In two files no base feature is found for it
      (`Game Controller PCB v7`, `Eagle tutorial video v5`).
    - **An id that is no object of the stream**, 0 / 16, 12 files: the selection's text
      names an id no object of the stream has
      (`github/doudar__SmartSpin2k/Hardware/Common Assets/Inserts/F3D_Designs/BH SB3 spinbike Insert v2.f3d`:
      extrude 3901, "Extrude 4", standing between the base feature and Sketch 1, pieces
      3921 of "sketch" 6521 with 3 entries). Not looked at
      further. Once the id is an object of another class
      (`github/EtteGit__EnragedRabbitProject/usermods/Orbiter_Toolhead_Sensor/CAD/Orbiter Toolhead Sensor Mount v3.f3d`,
      component "Omron_D2F_Bottom").
    - **Selections of several sketches** under one extrude, 1 (1) / 7, 8 files. The sketches
      lie in one plane and look the same way in every one found; their origins may differ.
      Sample `github/Ahmedshaikh77__Fusion-360/Basic Designs/Design 5 v1.f3d`: extrude 1224, a
      cut of 225 mm to one side with the sketches 268 and 401 (features 273 and 405); one cut
      for each sketch gives the stored solid. Others: a join or a cut in `Left Finger BioMech
      Prosthesis V2 beta.f3d` (169166), `BiomechanicalLegProsthesisWithSocket.f3d` (1914),
      `Arms_Body v1.f3d` (40723), `OpenHornet Canopy Bow.f3z` (669, 850), `Claw2D2 v41.f3z`
      (59773, 59810), `Prusawire.2026.R1_Modeled_Belts.f3z` (613, 5924, 268419); a new body in
      `Micro Class Drone.f3d` (41432, sketches 41363 and 40960). Four revolves of `Original
      Filter_Challenge Research_CAD.f3d` have such a profile too: 4641 a new body, 19613
      and 33111 a join, 32446 a cut. Not written: with 19613 tried as one revolve for
      each sketch, its component's history still fails in a boolean of SolidCraft's (SMLib's
      check refuses the result), and the other components have more reasons; nothing proves
      the rule. The regions of all its sketches drawn as one outline on one sketch read every one of them;
      SolidCraft does not build that component either (the same check, and OffsetFaces4).
    - Not seen: a sketch of the own component behind the extrude; a sketch whose feature
      the timeline does not hold; a selection without the id text.
  - **Pieces object**, after the s8 name: `00 00`; a reference to the selection; **u32
    the number of entries**; each entry = one **outline** (the selected regions merged),
    u32 n, n **regions** (the outline's single faces); after the last entry 19 bytes (the
    second header). An outline or a region = u32 the number of loops, the loops; a loop =
    u32 the number of records, the records, **one byte: 01 an outer loop, 00 a hole**.
    All 13168 pieces objects of the 2382 designs parse so to their end.
  - **Record, 40 bytes**: u32 kind (3: 277489; 2: 19695, streams 3 and 4 only; 0: 17: no
    difference in meaning found), u64 the curve's `crv_primary_id`, u64 the curve's
    `crv_secondary_id` or 0 (0 in 278610, set in 18591), **u32 sense, u32 piece, u32
    pieces**, u64 0.
  - **Piece and pieces**: the curve is cut where the other curves named in the same loop
    meet it (crossing, touching or end on it); the parts are numbered from 1 along the
    curve's parameter (a line from its start; an arc counter-clockwise about its normal
    from its start angle); `pieces` is their number and `piece` the one meant. A full
    circle cut n times has n parts and part 1 is the one that holds its angle 0, unless a
    cut lies at angle 0. An uncut curve has 1 of 1.
  - **Sense**: 1 = the piece is run along the curve's parameter, 0 = against it (0:
    156360, 1: 140841). The records of a loop are **not in order**: chain them by their
    end points. Run so, **the material is to the right**: an outer loop runs clockwise
    and a hole counter-clockwise seen from the sketch's +z (7 of the 9721 read
    profiles hold an outer loop that runs the other way: take the flag, not the turn).
  - **Counts**: entries in an object 1: 9815, 2: 1744, 3: 380, 4: 628, more: 601;
    regions in an entry 0: 22397, 2: 2290, 3: 935, more: 1567, never 1 (an outline of one
    region stores none); loops in an outline 1: 22223, 2: 3813, 3: 314, more: 839; outer
    flags in an outline exactly 1: 26978, more: 211 (regions that do not touch), none 0;
    in a region 1: 23324, 0: 6 (all in object 235181 of design 8 of
    `e9f0e066150def5c563b`); the outer loop is first in 26946 outlines and later in 650.
  - **What a profile is**: the sum of its entries' outlines; an outline is its outer
    loops less its holes. **Several profiles of one extrude are several entries**; a
    region bounded by curves of several sketch loops is one loop whose records name
    pieces of each (the cut numbers above); circles inside a selected plate are hole
    loops (a plate with 7 holes: object 381 of design 1 of `c548c7cd1103f0e1a0e4`, 1
    entry, 8 loops, 3 regions, 653.2008 mm³ = stored).
  - **Traps found**: (1) sketch curves lying exactly on each other give a record each in
    one loop (`BooleanAdjacent.f3d`: 5 records for a rectangle): keep one of pieces with
    the same ends and middle. (2) An outline can hold the same loop twice (design 33 of
    `968bf7af111cbf3b6328`: outer loop and hole each twice; counted once the area is
    1.0134352 cm², × 6 mm = 608.06 mm³ = stored; 121 read profiles hold one): count
    equal loops once. (3) The regions say the same as the outline: their areas sum to
    the outline's in 2090 of the 2264 profiles where both are read (174 differ: not
    looked at; the outline is what the volumes confirm).
  - **Over the 12203 profiles of the listed extrudes** (lines, circles and arcs in the
    plane, the rules above): 9721 give an area. The others: the loop does not chain 892;
    a curve id not among the sketch's entities 661 (curves the sketch no longer holds:
    "A profile whose curves the sketch no longer holds" above); a spline or an ellipse 443; the loop is not closed
    176; the cut count differs from the record's 264; a curve off the plane 46.
    **Not worked out**: lines that overlap in part (`BooleanOverlap3Way.f3d`: one curve
    twice in a loop with opposite senses; `BooleanSeparate.f3d` object 713), which is
    the first lead for "does not chain" and for the differing cut counts (cuts by curves
    outside the loop would be the second); samples: design 4 of `21f736adf7a654743a23`
    (4 profiles), design 2 of `946b88961450785ccaed` (552), design 7 of
    `be3fb4177f31d1bea2e2` (621). A profile that fails any of this is not written.
- **Checked by volume** on the 49 designs whose feature list is sketches and extrudes
  only (`autodesk2sc FILE --check` gives the stored volume): in 34 every extrude is one
  side, a distance, with its profile read; Σ ± area × |distance| is the stored volume to
  1e-6 in 28 (16 of the 18 with new bodies only, 12 of the 16 with joins or cuts; some
  are copies of one design: `4-3` = `4-5 Sample File.f3d`, design 13 of
  `641992bb91ff0366c027` = 48 of `a26a26d5165a618d0db8` = 13 of `cf946d50375d1a5db81a`).
  The sum is only the volume when a join does not overlap what is there and a cut lies
  wholly in it.
- **Checked by the solids** (`fusion_core::history`, each design alone through
  `autodesk2sc FILE -o DIR` and through the plugin, the same on both): SolidCraft builds
  from the sketches and extrudes exactly the stored solids (body count; volume, area,
  bounding box and centre of mass of each body) in 29 of the 49. That holds the sketch's
  frame, the direction rule (the normal times the distance's sign), the
  three operations and the profile's regions together, which the volume sum does not.
  The other 20, by the first thing that stops them: 9 whose solids are not carried over
  when the member design is opened alone (`root-occurrence`: nothing to check against;
  all members of a `.f3z`), 5 with a profile of faces, `Design 22 v1.f3d`, which starts from
  an object, design 37 of `be3fb4177f31d1bea2e2`, whose history SolidCraft builds as two
  bodies (the join of the flange that starts at an offset, face to face on the hub, does
  not unite them; the stored solid is one),
  2 with a sketch text's lines `16DEFC4D` (designs 2 and 5 of `946b88961450785ccaed`, read
  since; "Lines that shape a text or a spline"), 1 with a line that leaves its sketch's plane (design 7 of
  `cdd00e3067bc49fe6fc5`), and design 3
  of `33077559a6a90050cd05`, whose history builds the 20 mm square of its stale profile
  and not the stored 40 mm one. 3 more designs hold sketches and no extrude. 14 of the
  52 are `.f3d` files (9 come in as history); the others are members of `.f3z` archives,
  which open as designs of several components.
- Not matched by volume:
  - design 3 of `33077559a6a90050cd05`: the profile is a square of 2 cm (curves 103,
    105, 107, 108), the stored body 40 × 40 × 1.6 mm; lines 302 to 324 have object ids
    above the extrude's 255. The sketch was changed after the extrude and the pieces
    kept the old ids by the look: **a profile may be stale**; not explained.
  - design 24 of `641992bb91ff0366c027` (= 17 of `a26a...`, 25 of `cf94...`; stream 3,
    2 entries): stored 1264.27 cm³ = 1254 + 34.2329 × 0.3, the profile read gives
    6.846571 (a fifth) and the distance 0.2. Not explained.
  - design 37 of `be3fb4177f31d1bea2e2`: joins that overlap; the sum is not the test.
  - design 33 of `968bf7af111cbf3b6328`: the repeated loops above (matches once they
    are counted once).
  The 15 others: a profile not read (8) or of faces (6) in most; else a start offset, a
  symmetric extent or an extent through all.
- **Checked by box** on the designs with one sketch, one extrude and one body (53): the
  box of the sketch's lines and circles swept by the distance against the body's box is
  equal in 27 of 32. The 5 others: design 21 of `b697c35e3c816fd2ad83` has sketch curves
  outside the profile (the profile's 636.167 cm² × 3 mm is the stored volume); design 33
  of `968bf...` likewise (above); designs 12 of `a1509ac8f21d558b353d` (Fillet,
  OffsetFaces), 29 of `b5492214701c95e8efee` (Fillet) and 11 of `be3fb4177f31d1bea2e2`
  (Thread, modelled) have features after the extrude that change the body.

#### Revolve

`E3849A15`, 423 objects in 169 designs of 100 files, 418 in a feature list; class version 1
(streams 3, 4 and 5) and 2 (streams 5, 7 and 8). Samples walked: object 345's revolve of
`revolve tool v1.f3d` (`github/MDMUZAMMIL-19__Fusion-360-CAD-ECAD/Starting Fusion360/revolve
tool/`), the four of `Design 10 v1.f3d` and object 267 of `Design 18 v1.f3d`
(`github/Ahmedshaikh77__Fusion-360/Basic Designs/`).

- **Header, a fixed sequence of fields** from offset 19 (all 423 parse so
  up to the profile):
  1. `00`; a byte F (1 in 295, 0 in 93); when F = 1 a u32, the number of named values
     ("The named values" of an extrude; 0 in every revolve).
  2. **u32 the operation `a`, as an extrude's: 4 a new body (216), 2 cut (138), 1 join
     (66), 3 intersect (3; proved, "The operation 3" below).**
  3. u32 2 (all).
  4. **The settings: five bytes b0 to b4 in class version 2, four in version 1**, which are
     b0, b2, b3 and b4 by the look (each of its two values then fits). Version 2:
     `00 01 01 00 00` 289, `01 01 01 00 00` 34, `00 00 01 00 00` 22, `00 01 01 01 00` 16,
     `00 01 00 00 00` 2, `00 01 01 00 01` 1; version 1: `00 01 00 00` 58, `00 00 01 00` 1.
     - **b4 = 1: two angles**; **b3 = 1: symmetric** (both below).
     - **b2 = 0: a surface body** ("A profile of single curves" below).
     - b1 = 0 changes nothing the solids show: a full turn like any other in the 22 there
       are. In 20 of them (all of `MGB_3.f3z`) the axis does not lie in the plane the
       sketch's frame gives (the sketch has no placement, its frame is the identity and its
       lines lie in another plane, which holds the axis: "A sketch in another plane than its
       frame's" below); of the 320 with b1 = 1 where the
       two were compared none is so. The other two are `OneRing_v2.f3d` 30343 and 53802, with
       the axis in the plane. What it says is not known.
     - b0 = 1 only in full turns (`Ball Joint v0.f3d` 379 and 560, `Advance Design 1
       v1.f3d` 1734): an extent of a full turn by the look.
  5. Six references: **the AgainstAngle item** (null in 405, set in the 18
     with b3 or b4 = 1), **the
     AlongAngle item** (set in all), **the holder `2CA5A1CD` of the axis**, null (all),
     an object `63D2920D` (all), null (all). The two that are null everywhere are where
     an extent to an object would stand, by the place; no sample.
  6. u32 count (1 in all) and **the holders `2CA5A1CD` of the profile**.
- **The tail**: the lists of bodies ("The bodies an extrude or a revolve acts on"), then
  s16 a GUID, `00 00 00`, a u32 (6 to 9) with a list of parts.
- **The angles** are parameter items `D91D429C` with the roles `AlongAngle` and
  `AgainstAngle`, radians. AlongAngle is 2π in 400 of 423. Others: `Design 10 v1.f3d`
  (20°, 25°, 30° joins 656, 848, 709; 30° new body 762), `Design 18 v1.f3d` 267 (−235°,
  new body), `TinyEngineer.f3d` 804424 (−10°, join), design 26 of `f1383585…` 6965 and
  7222 (−5°, cut).
- **The side of the angle: a positive AlongAngle turns the profile to the side the
  sketch's normal points to** (the normal of the sketch's placement, x × y), whichever
  way the axis line points. Proved by the stored solids: `Design 10 v1.f3d` Revolve3
  (30°, a new body of four solids, axis vector (−1, 0, 0), sketch plane z = 12.5 cm):
  turned that way the four solids are the stored bodies 2 to 5 in volume, area and
  centre of mass (12670875.468 and 13939685.490 mm³ at z 200.274 and 293.829 mm); turned
  the other way they are their mirror images about the sketch plane (z 49.726 and
  −43.829). Revolve1, 2 (axis vector (0, 1, 0)) and 4 of that design then give the stored
  body 1 (749318867.454 mm³, the same centre of mass), and `Design 18 v1.f3d` 267 (−235°
  about (0, 0, −1)) the stored body 1 (902082.0548 mm³). **Ruled out: a right-hand turn
  about the axis line's vector** (it gives Revolve3's mirror image, the axis pointing
  along −x there and along +y in Revolve1).
- **Symmetric (b3 = 1): the profile turns by AlongAngle to each side of its plane, the
  whole turn is twice AlongAngle.** AgainstAngle holds the same value in all. Proved by the
  end planes of the stored solids (the planes through the axis whose tags hold the
  revolve's id of the table `5D89B935`), their angle from the sketch's plane:
  `Filter_Challenge Exercise_CAD.f3d` 5803 (10°: ±10°), of `Top_Assembly_112926.f3z` design
  `62a2655b…` 6593 and 6736 (30°: ±30°), `9f7c01e0…` 1822 (54.18°: ±54.18°) and `d3a8740d…`
  1191 (37°: ±37°). 360/360 is one full turn, without end planes (`UAV_V1.f3d` 2548, 4027,
  5127; design `8f5d87e8…` of `Air_Quality_Sensor_Assembly.f3z` 6240).
- **Two angles (b4 = 1): AlongAngle turns to the side the sketch's normal points to,
  AgainstAngle to the other.** One sample, `TinyEngineer.f3d` 206033 (Along 90°, Against
  30°): its stored end planes stand at +90° and −30°, with stored vertices on the −30°
  side.
- **The operation 3 is intersect.** Two samples, each a half disc turned to a full ball:
  the body it acts on is stored with a face on that ball, material inside and nothing
  outside. `z_joint_lower_x4.f3d` 597 (radius 39.657 mm): 123 vertices of the body inside
  the ball, 11 on it, none outside. Design `19f3a655…` of
  `Prusawire.2026.R1_Modeled_Belts.f3z` 6207 (radius 16.75 mm): the 199 vertices of the body
  with that face reach the ball and none passes it, those of the body beside it do. A cut
  would have left no vertex inside, a join none either. The third, `rover_2020_wheel_flex.f3d`
  7529, was not settled by its solid; its axis is ("The axis of a face" below).
- **So is an extrude's 3, and its list 3 names the bodies it keeps to**, as a cut's does. Sample:
  `Impeller` of `Powersports Water Pump Assembly.f3d` (`autodesk-learn-cam3x-…-pwp-base`), extrude
  18299 on the turned blade blank (record 18199, 3816 mm³) beside the base disc (18142, 1351 mm³).
  As an intersect of the blank alone it leaves one blade of 60 mm³; five of them joined to the disc
  give 1648 mm³ and the bounding box of the stored solid (1617.6 mm³; its later bore takes about
  105 mm³, its fillets and Extrude4 add). As a cut the blank keeps 3736 mm³ and the part stands to
  z = 3.81 where the stored one ends at 0; as an intersect of both bodies the disc is lost. An
  intersect can leave two pieces, one with a new body record: `DecorativeVase.f3d` 2350 (2782).
  The components that have one stop on something else: SolidCraft's fillets (`Impeller` Fillet2), a
  shell of 4 mm (`Vase.f3d`), pieces not told apart (`DecorativeVase.f3d`), other kinds.
- **The axis**: the holder lists one selection.
  - **`5A1BF548`** (about 375): `00 00`; a reference to what is picked; u32 1; s16 `$`;
    s16 a GUID; u32 2; u32 0 or 1; u32 1; a reference to the copy `50AEE8B4`. What is
    picked: **`E2CEFD18`, a line of a sketch** (about 291; u64 at 29 the sketch object's
    id, u64 at 37 the entity's number, in a pick of 49 bytes at 33 and 41: the last two
    u64; **from offset 19 a pick is `00`; a u8, 1 when attributes follow: u32 count, each s8
    name, s8 type and the value**; a u64, 0 or an object id; the two u64. Of 12575 picks
    of the sample files 11993 have the byte 0 (45 bytes), 547 a count of 0 (49) and 35 one
    attribute: `ENTITY_RECIPE_OBSOLETE_ID` (`IntrinsicMetaTypeuint64`, 113 bytes) in
    `Prusawire`, `entPro` (`StrongRefMetaType`, a reference to a point `CB4F4CC2`, 91 bytes) in
    `Turbine.f3d` 719: what they say is not known, the curve is the one named), or **`90055C05`, whose u64 at 21 is the id of an
    axis object `19031004`** (an origin axis or a construction axis; about 84).
    **The number is the line's `crv_primary_id` in that sketch, and the line taken through
    the sketch's frame (`F47A46FB`) is the axis**: so in all 304 that have both the line and
    a copy, against 287 through the placement. 4 more name a number the sketch does not
    list (design `c18f2f7b…` of `Prusawire.2026.R1_Modeled_Belts.f3z`, 1299 to 1485) and
    have a copy.
  - **Without a copy** (6, all in design `7efdfef0…` of `the-circuit-graver-ii v42.f3z`:
    15280, 72125, 237962, 243353, 248065, 262571): the pick is a sketch line and says it
    all. Checked in the first three: sketch 13184, number 109, the line (0, 8.1, 0) along −y,
    and every stored cylinder and cone the revolve made has that axis.
  - **`5662F619`** with a recipe `7ACC2A03` (14): in 11 its copy is `C46D3EEB`, **a face,
    without geometry** (`Chip Hook Handle Shape Change.f3d` 636 has two such copies), in 3
    `50AEE8B4`, **a straight edge** (`UAV_V1.f3d` 4027, design 16 of `c548c7cd1103f0e1a0e4`
    37482 and 37544).
  - **The axis of a face is the axis of the stored faces that have exactly the tags of the
    recipe's first entry** ("The face a selection names"; the recipe is a
    `face_recipe_data` of one entry). In 10 of the 11 they are cylinders on one line, which
    lies in the sketch's plane, and the faces the revolve made stand on it:
    `rover_2020_wheel_flex.f3d` 2707 (through x −331.978, y −119.956 mm along z),
    `nozzle_probe.f3d` 752 (y 0.6 mm), design `8b6ffefc…` of `Top_Assembly_112926.f3z` 594688
    (y 140 mm; a face of two tags), `Pen Cap Internal Threading.f3d` 428, `Chip Hook Handle
    Internal Threading.f3d` 438, `Chip Hook Handle Shape Change.f3d` 438 and 636; where the
    revolve made a sphere its centre is on the line: `TinyEngineer.f3d` 3343666,
    `z_joint_upper_x4.f3d` 1758, `z_joint_upper_hall_effect.f3d` 1655. No cone or torus was
    picked.
  - **A face goes on taking in tags after it was picked.** No stored face has exactly the tags
    of the eleventh, `rover_2020_wheel_flex.f3d` 7529 (recipe 7550, 25 tags: `5` [980, 990,
    1014] to `5` [980, 1015]). Three have all 25 and five more (`5` [980, 990, 1020 to 1024,
    1015]), which later instances of the pattern gave the bore: blob `aa754589…` faces 9 and
    1040, `44dc9714…` face 254. All three are the cylinder of radius 48.5 mm about the line
    through x −331.978, y −119.956 mm along z, the axis of 2707 of the same component.
- **The copy of a line `50AEE8B4`, as an axis holds it**: `00 00`; 6 f64, **the start
  and the vector of the line, cm, in the component's coordinates** (`revolve tool v1`
  345: start (0, 0, 0), vector (0, 0, 5); `Rudder.f3d` 628: vector (0, 2.2, 0);
  `[a]_Thumb_Nut_x3.f3d` 902 and `3102 Mini Joystick.f3d` 8257: start (0, 0, 0.175),
  vector (0, 0, 2.075)); then
  - of a sketch's line: a reference, `00`, a reference, a byte, a reference. The byte 0:
    **16 f64 follow it, the frame of the sketch** by rows as a placement's (232 bytes in
    all; `revolve tool v1` 345: rows (1, 0, 0, 0), (0, 0, 1, 0), (0, −1, 0, 0)); the byte
    1: none (104 bytes; 224 with three references into another stream);
  - of an axis or an edge: `00 00 00 01` and a reference (84 bytes; 124 with a reference
    into another stream; 74 for an edge, and `UAV_V1.f3d` 4027 has that lead too).
- **The profile**: a holder with a selection `4BD53E5A` and its pieces `0D57BD2F`, as an
  extrude's, in nearly all; faces (`5662F619`) in 4, single sketch curves (`5A1BF548`)
  in 3.
- **A profile of single curves** goes with b2 = 0, in all 3, and makes a surface body: the
  revolves 557 of design `a0435089…` and 15921 of `130cbe40…` of `entire assembly v5.f3z` (22
  curves), and 1010 of design `6b218f6c…` of `TheHelmet.f3z` (one curve). The stored faces
  of 557 lie in a body whose 21 faces all have the flag `sides` of a surface body. No
  Thicken names the bodies of 557 and 15921.
  - **1010 is symmetric by AlongAngle to each side**, as a solid is: settings `00 00 01 00`,
    16°, a circle of radius 135.865 mm (sketch 508). Thicken 1279 (−2 mm) makes a solid of
    it: tori of the radii 71.136 and 135.865 or 133.865 mm, ending at ±16° from the sketch's
    plane.
  - **Its Thicken names the whole body** (`9716F783`), and the copy `C46D3EEB` of that
    selection (1293, number 18) is the body's record in the model blob, not a face's: the blob
    has the body's one face twice (records 136 and 139, tag `6` [336], the operation of 1010),
    a torus of minor radius 135.865 mm.
- **A sketch in another plane than its frame's**: in six components of `MGB_3.f3z` (sketch
  512 of revolve 727; 543 of 758 in two designs; 261399, 262549 and 263594 of 261668, 262818
  and 263863) the sketch has no placement, the identity as its frame
  `F47A46FB` and four lines, all in y = 0. The axis is one of the lines, and its copy lies in
  y = 0 too. Of 727 the stored faces its operation 420 made are the lines turned as they
  stand: the planes square to the axis through (13.584, 0, 25.333) and (27.492, 0, 11.180) mm,
  the ends of two lines, and the cone of the sine 0.8396, the slope of the third against the
  fourth, the axis. So the coordinates of the lines are right as they stand, and only the plane z = 0
  of the frame is not the sketch's. Which way the sketch's normal points no field was found to
  tell; all are full turns, which do not need it. The two other revolves of each component
  (1181 and 1230 of the first design) turn a second such sketch: 551 has ten lines in y = 0, of
  which 571, on the x axis, lies in z = 0 as well and two run at other heights along x.
- **Checked by the solids** (a component whose history holds a revolve and gives exactly
  its stored solids in SolidCraft, `tools/check_fusion.py`): `G2 Insert`, `Pen Tip` and
  `Pen Body` of `CAM Turning Pen Assembly.f3d`, `Single Piston - 1.05 x 0.625` of
  `Precision Machining Caliper - INCH.f3d`, `lens` of `oat_guide_scope.f3z`,
  `CasterWheelFront` and `SpacersPCB` of `Robotito v3.f3z`; with the settings `01 01 01
  00 00`: `Roller` of `Advance Design 1 v1.f3d` and `Piston (1)` of `Engine _ Piston &
  Crank Shaft v1.f3d`. All are full turns; the angles below a full turn are proved by
  "The side of the angle" alone, where the design as a whole fails for another reason
  (below).
- **Open**:
  - The settings b0 and b1 (above); a second sample of two angles, and one of a negative
    angle with b3 or b4; an extent to an object (no sample found); the tail. No end planes
    were compared for the symmetric 4946865, 4956479 and 5228924 of
    `TinyEngineerHalloween.f3d`.
  - **A hole, not the revolve, is why `Inner_fixture_3Dprint` of `OneRing_v2.f3d` differs**
    (revolve 53802, `00 00 01 00 00`, built as a plain full turn: 16617.81 mm³ against the
    stored 16606.72). The stored faces are the turned disc (radius 9.4, height 60 mm:
    16655.468 mm³) less one frustum from radius 3 to 0.5 mm, 4.330 mm deep: 16606.722 mm³. That
    is Hole 377774: countersink 6 mm at 60°, diameter 1 mm, depth 2 mm. The depth is
    less than the countersink's own there, and Fusion stores the countersink alone with a
    flat end (one sample).
  - `Design 10 v1.f3d` and `Design 18 v1.f3d` build every solid right and still differ
    in the body count (5 and 4 stored, 1 built) while the solids a later join took in
    whole count as bodies of the component: they are still stored. The join lists them as
    used up ("The bodies an extrude or a revolve acts on"); without them both are equal.
  - `Pen Cap` of `CAM Turning Pen Assembly.f3d` (one sketch, one full turn): the built
    solid is the profile's region turned (5528.67 mm³, by hand 5528.65) and the stored one
    is 6213.20 mm³ in the same box: something beside the component's own features adds
    685 mm³; not looked for.

#### Box and Cylinder

`F193B033` Box (111 objects, 87 in a feature list) and `6AA4C36C` Cylinder (76, all in a
feature list). Both class version 0; streams 3, 4, 5 and 8. They
name no sketch and no profile: a plane's placement, a place on it, and sizes.

- **The record, a fixed sequence of fields** from offset 19 (all 187 parse so):
  1. `00`; a byte F (0 or 1); when F = 1 a u32 number of named values, as an extrude's (0
     in all).
  2. Byte 01; **u32 operation**, the extrude's numbers; byte 01. In the feature lists: Box
     4 new body 64, 1 join 18, 2 cut 3; Cylinder 27, 40 and 9. 3 is not seen.
  3. References. Box, seven: its definition `CAA90BED`; the parameter items (`D91D429C`) of
     DistanceX, DistanceY and DistanceZ; the placement `7B6C3C2D` of the plane it was drawn
     on; the items of OffsetDistanceX and OffsetDistanceY. Cylinder, four: `92112554`, the
     items of Diameter and Height, the placement. The placement is null only in Boxes of no
     feature list ("No placement" below).
  4. A byte: 1 = no matrix follows, the identity (16 Cylinders); 0 = 16 f64 by rows, **its
     own place M** (cm).
  5. The lists of bodies, three or four, the GUID and three bytes 0: the extrude's ("The
     bodies an extrude or a revolve acts on").
  6. u32 count and references of inputs, a u32, the name (`BoxPrimitive1`, localized), and at
     the end the list `3A6D1E62` of its items. Not looked at further.
- **Where it stands** (proved): the frame is **T = X·P·M**. M is in the plane's coordinates,
  P is the placement's matrix (the identity when it stores none), in the coordinates of the
  component whose face or plane the shape was drawn on, and X, the transform `2DF7DA30` the
  placement refers to, takes those to the coordinates of the shape's own component ("The
  holder's transform": as the two stood when the shape was made). A cylinder's axis is T's
  z through T's origin, its radius Diameter / 2, and it reaches from 0 to Height. A box
  reaches from OffsetDistanceX by DistanceX along T's x, from OffsetDistanceY by DistanceY
  along y, and from 0 to DistanceZ along z: **T's origin is a corner, not the middle**. A
  negative Height or DistanceZ goes to −z.
- **No placement** (proved): 24 Boxes of six electronics designs, all new bodies held by the
  timeline alone, each the body of a part made for the board (`Basic_Arduino v1.f3d` 483 to
  1657, `6516 GP8403 I2C DAC.f3d` 1051 to 3131, `tutorial3 v1.f3d` 587 to 939). M alone places
  them, in the component's coordinates: T = M. All 24 components built so equal their stored
  solid. Every M is stored and only moves (in the plane z = 0), every offset is 0. A
  Cylinder without a placement is not seen.
- **The placement `7B6C3C2D`** goes on behind its matrix like a holder: a reference to the
  selection it was drawn on (`5662F619` a face, `5A1BF548` a plane), two to `2E3AC990`, one to the
  `2DF7DA30`. Every placement of a listed Box or Cylinder has exactly one.
- Evidence: the faces of the stored solids whose tags name the feature's operation
  (`5D89B935`). All 76 Cylinders have a face of the radius about the axis, and both ends. All
  87 Boxes have all six planes at X·P·M. At P·M only the 60 whose X is the identity have
  them, and never all six (0, 2, 3 or 4) the 27 whose X moves: `uniDelta.f3z` 13006,
  31430, 67745 and 134393; 4375 and 4507 of ten `Case_Revision 1` and of `SmartBike2k Assembly
  v5.f3z` (4507: 5 cm along y); `Handregler_v132.f3d` 147716. X is the identity in all
  76 Cylinders: a moved one is not seen.
- **Offsets** are 0 in all Boxes but three: `Machine v68.f3z` (and its copy
  `bed-assembly`) 225, OffsetDistanceX 3.5 cm, and the `Optical Path` design of
  `AzelogluLab__Sensor` 605, OffsetDistanceY −1.16 cm: the first corner is the offset, with its sign.
- Negative heights: `Cardan Joint`, `Geneva Wheel`, `Design 4`, `4-4 Sample`,
  `5036 RGB Matrix` 599, `vz200` 114224 and 115010, `uniDelta` 67745.
- A box turned against its component's axes: `vz200` 88490 and 88675, `Case_Revision`
  4375, `Left Finger BioMech Prosthesis V2 beta` 18390 and 62095, `uniDelta` 67745 and
  134393.
- Not seen, so not known: the operation 3, a negative DistanceX, DistanceY or Diameter, a
  zero size, named values. What the definitions `CAA90BED` and `92112554` hold is not read.

#### Sphere

`04A353F2` (`SpherePrimitive`), 20 objects in 9 files, all in a feature list; class version 0,
streams 5 and 8. A Cylinder's record without a height, in another order:

- From offset 19: `00`; a byte F and, when it is 1, the u32 number of named values (0 in all);
  **u32 operation** (4 in 18, 1 in 2), with no byte 01 in front of it as a Cylinder has; byte
  01; references to the placement `7B6C3C2D`, to the item of Diameter and to `B556C40D` (it
  holds a face copy `C46D3EEB`); the byte and the matrix M as a Cylinder's (no matrix in 15);
  the lists of bodies, the GUID and the rest as there.
- **Its middle is the origin of X·P·M** (proved): in all 20 a sphere face with that centre and
  the radius Diameter / 2 is stored. X is the identity in all; M moves 5
  (`Left Finger BioMech Prosthesis V2 beta` 75387, `ESP32 Time Server enclosure.f3z` 20466,
  `New assembly.f3z` 4432, `Toy Car with Animatiion.f3d` 3265 by 21 cm; the last is one of
  three stored sphere faces there). Which way the poles point is not looked at.
- The two joins: `TinyEngineer.f3d` 844359 and `ESP32 Time Server enclosure.f3z` 20466.

#### Torus

`13BE0EF0` (`TorusPrimitive`), 4 objects in 3 files, all in a feature list; class version 0,
streams 3 and 5. A Sphere's record with other references and one number more:

- From offset 19: `00`; the byte F and the number of named values; **u32 operation** (4 in 2,
  2 in 2); byte 01; references to the item of MajorDiameter, to the placement `7B6C3C2D`, to
  the item of MinorDiameter and to `36D375CD` (it holds a face copy, as a Sphere's `B556C40D`
  by the look); the byte and the matrix M as a Cylinder's; **u32 position**; the lists of
  bodies, the GUID and the rest as there.
- **Its middle is the origin of X·P·M, its axis that frame's z, the radius of its tube
  MinorDiameter / 2, and the position says the radius of its ring** (proved by the stored torus
  faces of all 4; D and d the two diameters):

  | position | ring | sample |
  |---|---|---|
  | 0 | D / 2 | `Monitor_5-Zoll.f3d` 66251 (80, 20 mm: 40) |
  | 1 | (D + d) / 2 | `HapCompass.f3z` 62021 (17, 2 mm: 9.5) |
  | 2 | (D - d) / 2 | `round_hydrogel_mould_smaller v5.f3d` 676 (7, 2.5 mm: 2.25), 829 |

- The ring may be narrower than the tube: 829 has 0.425 and 0.975 mm, a cut whose stored face
  is that torus. The solid is then the outside of it, without a hole.

#### Coil

`DB2E4EDC` (`CoilPrimitive`), in 11 corpus files, class version 0: `ThorHammer.f3d` 747,
`screw_handle.f3d` 374, 454, `Adjust_screw.f3d` 493, 561, `single chanel assmebled (spring).f3z`
1117 (the same in `multi_channel_assembled_v3.f3z` and `single_channel_assembled_v3.f3z`), `body.f3z` 6461, `EnderWire-Open-Initial.f3z` 415, `the-circuit-graver-ii v42.f3z` 812, three
ball screws of `CNC-Router v34.f3z` 3962, `Halo Controller v137.f3d` 306649 (read by the same layout, not compared with its solid).

- From offset 19: `00`; the byte F and the named values as a Box's; `00`; **u32 operation** (4, 2);
  **u32 measure**; references to the item of Diameter, of Height (or `00`); **a byte 1** (in all,
  and all are right-handed: the hand by the look); the item of Pitch (or `00`); `DA1231DE` (by its
  place the face it made); the placement `7B6C3C2D`; the byte and the matrix M as a Cylinder's; the item
  of Revolutions (or `00`); **u32 position**; the item of SectionSize; **u32 section**; the item of
  TaperAngle; the lists of bodies as a Cylinder's.
- **measure**: 1 turns and height, 2 turns and pitch, 3 height and pitch; the item not told is `00`.
- **position** of the section from the diameter: 1 inside (graver, body), 2 its middle on it
  (ThorHammer), 3 outside (EnderWire).
- **section**: 1 a circle, SectionSize its diameter; 3 an equilateral triangle that points away from
  the axis (`body.f3z` 6461), 4 one that points at it, **SectionSize its height**, not its side
  (`screw_handle.f3d` 374: 1.5 mm, the stored corners at radius 5 and 6.5 mm, ±0.866 mm along the axis).
  With the position inside, the outward one has its apex on the diameter and its base SectionSize
  nearer the axis: drawn so, 6461 is the 591.432 mm³ of the file's step (41.24); outward with
  another position is not in the corpus.
  2 is not seen (a square by the look).
- All of it is told by the stored solids' helix records (`helix_int_cur`, `helix_spl_circ`,
  `helix_spl_line`: range, centre, the two radii, pitch vector). The section lies in a plane through
  the axis; the ends are such planes; the height is the middle line's. It starts on the x axis
  of the frame X·P·M and winds about its z; a negative height (ThorHammer, -50) or pitch
  (graver, -8) runs against z, right-handed too. Told by height and pitch (measure 3), both are
  negative together (`body.f3z` 6461): against z, right-handed.
- A taper other than 0 is not seen.
- The stored solids of the three ball screws are not carried over by the reader, so nothing
  confirms those.

#### Sweep

`FCBB1707`, 98 objects in 40 designs of 33 files, 97 in a feature list (not `5906 Proto
Doubler PiCowBell` 5785); class version 5 (63) and 6 (35).
Samples walked: object 493 of `safety pin v2.f3d` (`github/MDMUZAMMIL-19__Fusion-360-CAD-ECAD/Starting
Fusion360/safety pin/`), 28853 of design `93c1e042…` of `Teaching+Wall+IND (1).f3z`, 133789
and 158934 of design `7efdfef0…` of `the-circuit-graver-ii v42.f3z`.

- **A guide rail** (kind 3). The profile is carried so that it keeps its place to path and rail
  both. In `screw_handle.f3d` 504 and `Adjust_screw.f3d` 714 path and rail are edges of the thread
  the Coil before cut, each a chain of helix edges about one axis with one pitch: what keeps its
  place to both is a rigid screw motion. The stored flanks are cubic
  splines laid near that screw: turned back by it, their points of `screw_handle.f3d` (step 6 of its
  history) are the profile's to 0.0006 mm at z 0, 6.901 (where two splines meet) and 12, and up to 0.004 mm
  off between, mostly to one side. So the file's cut is 3.7443 mm³ and the exact screw's 3.7115,
  `Adjust_screw.f3d`'s 4.9474 and 4.8384: the file's approximation, not another motion. The whole solid of
  `screw_handle.f3d` (1637.136 mm³, the rebuilt one 1638.291) is within the 0.0054 mm its faces are kept to. All rail distances
  (AgainstRailDistance, AlongRailDistance) are 1 there; AgainstDistance is 1 and AlongDistance 1
  where the profile stands inside its path, AgainstDistance 0 where it stands at the end. The rails of
  `prop_v1.f3d` 48963 and the six of `MGB_3.f3z` are sketch curves and are not screws: how the
  profile is scaled or turned between two such curves is open.
- **A guide surface** (kind 5, `body.f3z` 5926; a1 = 1). The holder names one face of a body, here
  the flank the Coil before made: a spline surface of degree 1 across and 7 along, whose two borders
  and middle line are helices of one axis and pitch, the path being one border. The surface is
  carried along itself by the path's screw, so the profile's place to it stays the same under that
  screw alone: carried so the sweep adds 6183.066 mm³, the file's step 6183.0708. A guide surface that is no
  such one is not in the corpus.
- **Header, a fixed sequence of fields** from offset 19 (all 98 parse so, to the end of
  the lists of bodies):
  1. `00`; a byte F; when F = 1 a u32, the number of named values ("The named values" of
     an extrude).
  2. **u32 the operation, as an extrude's: 4 a new body (55), 2 cut (29), 1 join (14)**; 3
     not seen.
  3. Three bytes a0 a1 a2; **class version 6 has a u32 K between a0 and a1**. `01 00 00`
     in 92.
     - a0 = 0 in 4: `the-circuit-graver-ii v42.f3z` 137193 and 137270 (the only two
       whose vector, field 5, is not the normal of the profile's sketch: their dot is
       0.715; the path is an edge of a body), design `523b08ae…` of
       `CENTERSTAGE_Off_Season_Fusion360.f3z` 1937 (a twist of 58.2°) and `prop_v1.f3d`
       49075. **The profile is carried as with 1**: in component `locker-test` of the first file
       both sweeps, a cut and a join square to an arc of 13 mm, give the file's own steps
       (3980.24004 and 3994.15092 mm³). What it says besides is not known.
     - a1 = 1 only in design `97e49969…` of `body.f3z` 5926, the one with a guide surface
       ("A guide surface" below).
     - K is 0 (7), 1 (1), 2 (11) or 3 (16), one value in each file but `prop_v1.f3d`: a
       mark of the release that wrote the object by the look; nothing of the body follows
       it.
     - `3-8 Sample File.f3d` 7805 has `00 00 61` here and `01 2c 22` in field 4, with every
       optional reference null: **bytes that were never set**. Its solid is an ordinary sweep's
       ("Checked by the solids"), so where b1 and b2 are above 1 neither field says anything.
  4. Three bytes b0 b1 b2: `01 01 01` in 94. **b0 = 0: a surface body** in the 3 whose
     profile is single sketch curves (`WonderWomanTiara.f3d` 2466,
     `BiomecanichalLegProsthesisPrototype_Version2.f3d` 950 and 1031).
  5. 3 f64, a unit vector: **the normal of the plane of the profile's sketch** (the same
     in 64 of the 67 compared; the opposite in `ba_drive_units.f3d` 253531 and 253688;
     neither where a0 = 0 in `the-circuit-graver-ii v42.f3z`).
  6. Ten references:
     1. **the AgainstDistance item**, 2. the AgainstRailDistance item, 3. **the
        AlongDistance item**, 4. the AlongRailDistance item ("The distances" below);
     5. null but in `body.f3z` 5926: a holder `2CA5A1CD`, **the guide surface**;
     6. **the holder `2CA5A1CD` of the path**;
     7. null in 89, a holder `2CA5A1CD` in 9: **the guide rail** (`Adjust_screw.f3d` 714,
        `screw_handle.f3d` 504, `prop_v1.f3d` 48963, six of `MGB_3.f3z`);
     8. an object `B3E4AB56` (all);
     9. **the TaperAngle item**, 10. **the TwistAngle item**: both null in 9 objects of
        older files (six of `Micro Class Drone.f3d`, two of `Halo Controller v137.f3d`,
        `3-8 Sample File.f3d` 7805), else 0 in all but 13 twists
        (`CENTERSTAGE_Off_Season_Fusion360.f3z` 971, 1937, 3063; nine of design `03aa0e97…`
        of `DECODE_Differential_Turret_Fusion360.f3z`, −4.6° to 6.5°; `Sideswipe_V3_Fusion360.f3z`
        12705, 3.5°). No taper but 0 is in the corpus.
  7. **u32 the kind: 2 (84) the profile square to the path; 3 (9) with a guide rail; 5 (1)
     with a guide surface;** **1 (4) the profile held parallel to itself**. 3 and 5
     stand exactly where the rail and the surface are set; 2 is proved by the solids (below), 1
     by a cut: `Y Idler` of the designs `78e8bf9f…` and `cdacaee4…` of
     `EnderWire-Open-Initial.f3z` (19344), with the profile kept parallel the body after Sweep1
     is the file's own step 17, and the nine steps after it are too. The other two are the
     surfaces of `BiomecanichalLegProsthesisPrototype_Version2.f3d`.
  8. u32 count (1 in all) and **the holders `2CA5A1CD` of the profile**: regions of a
     sketch (`4BD53E5A`, as an extrude's) in 83, faces of a body (`5662F619`) in 12 (the six
     of `ArmBot v1.f3d`, `5360 Mag Connector (3-pin, Right Angle, Pads).f3d`, five of
     `Rover_Full.f3d`), single sketch curves (`5A1BF548`) in the 3 surfaces.
- **The tail**: the lists of bodies ("The bodies an extrude or a revolve acts on"; 3 lists
  in 48, 4 in 50), then s16 a GUID and the rest as an extrude's.
- **The path**: the holder lists one selection for each curve, in the order the path runs.
  - **Curves of a sketch** (77 sweeps): selections `5A1BF548` as the revolve's axis has
    one ("Revolve", "The axis"): `00 00`; a reference to the pick `E2CEFD18`; u32 1; s16
    `$`; s16 a GUID; u32 2; u32 0 or 1; u32 1; a reference to the copy of the curve
    (`50AEE8B4` a line, `B0B3FA59` an arc). The pick's last two u64 are the sketch
    object's id and the curve's `crv_primary_id` in it (a pick of 45 or of 49 bytes).
    `safety pin v2.f3d`: holder 501, eight selections, all of the sketch object 178
    (Sketch1), numbers 0x67, 0x77, 0x6b, 0x7b, 0x6f, 0x79, 0x73, 0x7d: four lines and four
    arcs that chain in that order from the profile's point to the pin's other end.
  - **In an older file the pick leads to a name `90055C05`** in place of `E2CEFD18`, as an axis's
    does ("Revolve", "The axis"): its u64 at 21 is **the object id of the sketch's curve
    itself**. `3-8 Sample File.f3d` 7805: pick 9143, name 9145, u64 7136 = the spline
    `D82E012F` of the sketch.
  - **Several curves picked at once**: one selection `9FAA93B5`, laid out as `5A1BF548` but
    for two places: its first reference leads to a list `E2B2D4F5` (`00 00`; a reference
    back to the selection; u32 n; n references to picks `E2CEFD18`), and in place of the one
    copy it has u32 n and n of them, in the picks' order. Two in the files up to 150 MB, both of
    a ContourFlange: `Teaching+Wall+IND (1).f3z` 34815 (3 lines) and 34956 (2 lines).
  - **Edges of a body** (21 sweeps): selections `5662F619`, the class that selects faces
    for an extrude, each with a recipe `7ACC2A03` (327 to 506 bytes) and a copy `C46D3EEB`
    of 200 bytes, and a reference to the body record `D26351F0`. One selection in 12
    (`8-2 Sample File.f3d` 4722: holder 4737, selection 4740, recipe 4743, copy 4773, body
    4074), 9 in `z_tensioner_bracket_a_x2.f3d` 3655, up to 28. The selection starts `00 00
    01` where a face's has `00 00 00`, and its recipe is an `edge_recipe_data`. The copy
    is a face's copy ("A face picked for a fillet or a chamfer") with 10 bytes more: after
    the two GUIDs and `02 00 00 00 00 00 00 00` a reference to an object `4B31DA1B` (33
    bytes: `00 00`, a reference to a second recipe `7ACC2A03` of the same size, `00`). **Its
    number, the u64 at byte 21, stands in the list `E55D0457` of the component's `.smb` as
    a face copy's does**: 115 of copy 4773 is the third of the 23 numbers of list 26, so
    the edge as it was picked is record #3 of that blob. Eight copies of `8-2 Sample
    File.f3d` have the 200 bytes (numbers 26 to 29, 31, 56, 100, 115), one of them a
    sweep's; the ten of `Halo Controller v137.f3d` 357142 have 240 (numbers 94577 to
    94586, not looked at).
    - **The record is an `edge` that stands alone**: the fields of an edge of the stored
      solid's stream (an attribute, an integer, a null; then the start vertex, the start
      parameter, the end vertex, the end parameter, the coedge, the curve, the sense, a
      text), **the coedge null**: no face and no loop refers to it, only its two `vertex`
      records and its curve belong to it. `8-2 Sample File.f3d`, `.smb` record #3: `edge:
      $-1 2 $-1 $28 0.304692654 $29 2.8369 $-1 $30 F 'unknown'`, the curve #30
      `ellipse-curve: (0 -1.25 0) (-0 -1 -0) (5 0 0) 1` (cm): the arc of the circle of 50 mm
      about the Y axis in the plane y = −12.5 mm from 0.304692654 to 2.8369 rad, its ends
      at z = 15 mm. **It is an open arc, not a closed edge**, and so in all four files
      that wait for it: `8-3 Sample File.f3d` the same record; `6-12 Example File.f3d` and
      `6-12 END File.f3d` (Sweep 2610, selection 2628, copy 2661, number 96, record #3 of
      34) `edge: $-1 2 $-1 $39 -2.25273649 $40 -0 $-1 $41 F` on `ellipse-curve:
      (0 -2.5 -2.68431748) (-0 -1 -0) (-5.63693785 0 2.68431748) 1`, a circle of
      62.4344686 mm.
    - Looked at in every sweep along edges whose blob was read (56 selections in 11
      sweeps of 9 files): each number leads to such an `edge` with a null coedge and the
      sense forward, none with the same vertex at both ends. The curves: `straight-curve`
      (`z_tensioner_bracket_a_x2.f3d` 3655, five; 14 of the 28 of `Annelise.f3z` 31795),
      `ellipse-curve` (12 of those 28, the four files), `intcurve-curve`
      (`screw_handle.f3d` 504 and `Adjust_screw.f3d` 714, two each, from (5, 0, 0) to
      (0, 5, 12) mm and beside it). A number can stand in the lists of several blobs of a
      file (`the-circuit-graver-ii v42.f3z` 179472 and 179619, numbers 172 to 179: six of
      the eight stand in the lists of two or three blobs, and what the other list keeps
      at that place is another `edge`, a `face` (174) or a `body` (179)); the list of the
      blob of the sweep's own component is the one to ask.
    - The other sweeps along edges, by what holds them back besides: `the-circuit-graver-ii
      v42.f3z` 179472 (a cut, 1 and 1, four edges) and 179619 (a join, 0 and 1, four
      edges, behind that cut), `screw_handle.f3d` 504 and `Adjust_screw.f3d` 714 (cuts
      with a rail), `Annelise.f3z` 31795 (a cut, 0.18 and 0.18, 28 edges) and 47769 (a cut,
      0 and 1, seven edges), `Halo Controller v137.f3d` 357142 (a new body, 0 and 1, ten
      edges, in a component other features hold back), `z_tensioner_bracket_a_x2.f3d` 3655
      (a cut, 1 and 0).
    - **A whole path of edges.** The edges are listed in the order they follow each other,
      each drawn in its own sense. `z_tensioner_bracket_a_x2.f3d` 3655: nine lines and arcs of
      one plane; the profile stands at the end of the last one. Sweep1 takes 70.1101 mm³ away,
      as the file's own step does.
- **The distances**: AgainstDistance and AlongDistance are parameter items `D91D429C`
  without a unit, **each the share of the path the profile is carried, against and along
  the path's direction, from where it stands.** Along 1 with Against 0 in 57, both 1 in
  12, Against 1 with Along 0 in 15; others: 0.75 and 0.75 (`8-2`, `8-3 Sample File.f3d`,
  `6-12 Example File.f3d`, `6-12 END File.f3d`: one open arc, the profile in its middle),
  0 and 0.5 (the six of
  `MGB_3.f3z`), 0 and 1.03 (2, both of `ba_drive_units.f3d`), 0 and 0.688 (1), 0.18 and 0.18 (1). The two rail distances
  are 1 in every object that has them. **Proved by the stored solids for one form**
  ("Checked by the solids" below): with the profile at one end of an open path, 1 and 0
  as well as 0 and 1 give the whole path (`safety pin v2.f3d` has Against 1,
  `Teaching+Wall+IND (1).f3z` 28853 Along 1): the one that points off the path carries
  nothing. **With the profile between the path's ends, each share is of the part of the
  path on its side of the profile**, proved for the profile in the middle of one arc and
  two equal shares:
  - `8-2 Sample File.f3d`: the plane of the profile's sketch (x = 0) crosses the arc at
    π/2, its middle; half the arc is π/2 − 0.304692654 = 1.266103673 rad, and 0.75 of it
    is 0.949577755. **The blob with the history (`.smbh`) keeps the path as the sweep ran
    it, as two edges that stand alone** (null coedge, each with an attribute
    `sketch_attrib_def`), records #7 and #8: `edge: $27 -1 $-1 $28 0 $29 0.949577755 $-1
    $30 F` on `ellipse-curve: (0 -1.25 0) (0 1 -0) (0 0 5) 1 T 0 T 0.949577755` and the
    same about the other normal `(0 -1 0)`: from the profile's place (0, −12.5, 50) mm
    by 0.949577755 rad each way. The swept body's own edges run −0.949577755 to
    0.949577755 (the model blob's #429, #666, #683 and others), and its end faces are the
    planes with the normals (0.582026499, 0, ∓0.813169819) = (cos, 0, ∓sin) of that angle
    (`.smbh` #749, #1321).
  - `6-12 Example File.f3d`: the arc turns 2.25273649 rad, the profile's plane crosses
    its middle, 0.75 of the half is 0.844776184; `.smbh` #8 and #9 are the two lone edges
    `0 … 0.844776182` on the circle's two normals, each curve's major axis (0, 0,
    6.24344686) cm: from the point of the circle straight above its centre.
  - Both are confirmed by the build ("Checked by the solids").

  **Both 1 is the whole path, with the profile between its ends**: proved by Sweep1 of
  `link_1` to `link_6` of `ArmBot v1.f3d` (898, 1265, 1591, 2028, 2348, 2692; a new body
  each, line, arc, line in the root's sketch), whose profile's plane lies 0.006 to 0.41 mm
  inside one end of the path: the build of the whole path is exactly the stored solid.
  The same place, not judged: `5360 Mag Connector (3-pin, Right Angle, Pads).f3d` 4278
  (0.1 mm inside, its component's solids are not carried over) and `5906 Proto Doubler
  PiCowBell.f3d` 5785 (0.23 mm inside).

  **A share from one end of an open path of edges is of the path's own length, and above 1 the
  path runs on straight**:
  - `macro keyboard v2.f3z` 71537 (0 and 0.688, a straight edge, the profile at its end):
    the component's stored solid, exactly.
  - `[a]_y_endstop_pod` of `ba_drive_units.f3d` 253531 and 253688 (cuts, 0 and 1.03; a line, an
    arc of 3 mm, a line, 13.885 mm in all). **The profile stands 0.4 mm in front of the path
    and is carried from there as it stands to the path's end: always 0.4 mm behind.** The
    solid shows it: the cut's round walls begin at z = 14.0514 where the path's arc begins at
    14.4514, their end lies 0.4 mm before the arc's end, and the cut ends 0.0166 mm past the
    path's end = 0.03 · 13.885 − 0.4. SolidCraft carries a profile the same way, so the path
    is drawn from its own end and 0.4166 mm further than it goes: on the file's body of step 22
    the two sweeps then give its steps 23 and 24 (6244.25293 and 6243.43202 mm³; the areas to
    0.00001 mm²). A path run back to the profile's plane instead takes 0.0036 mm³ too much.

  **Which of the two items stands first is not fixed**: `HapCompass.f3z` 93350 (Belt) has them
  the other way round. The role each item names says which it is.

  Not proved: a part of a sketch's path (no sample), both 1 from outside the path, a closed path (taken as the whole of it, which the
  check of the solids decides: no sample with one opens whole), a profile that stands at no end and not in the middle, two shares that
  differ (the middle and equal shares do not tell "of the part on its side" from "of half
  the path", nor which way is along). Not settled: which way along
  the path "along" is. A lead: the two lone edges of the `.smbh` could give the path as
  run for any share and any curve, without the rule; which records belong to which sweep
  was not worked out (in both samples they follow the kept records of the top directly
  and carry `sketch_attrib_def`).
- **Checked by the solids** (the history built by SolidCraft 0.68.0, `solid.sweep` with
  the profile's region, the path's curves in the file's order and its defaults: the whole
  path, the profile square to it; compared with the stored solids):
  - `safety pin v2.f3d` (one sketch with the path of eight curves, a sketch with the
    circle of the profile on a plane at the path's end, Sweep1 a new body, Against 1 and
    Along 0, kind 2): exactly its stored solid, 729.5777 mm³ and 1949.0748 mm².
  - Component Handle of `Teaching+Wall+IND (1).f3z` (28853: a new body, five curves,
    Against 0 and Along 1): exact.
  - Component pcb-plate-t of `the-circuit-graver-ii v42.f3z` (158934: a join, 18 curves,
    Against 1 and Along 0): exact.
  - Read and built, the sweep not judged: pcb-plate-test of the same file (133789, as
    158934; the history differs in volume, area and centre of mass, and holds nine holes
    and two extrudes to a face besides); Pins of design `6b1cb53b…` of
    `EnderWire-Open-Initial.f3z` (19874, a join of three curves; the three bodies have
    2.5151 mm³ and 20.0267 mm² for 2.5152 and 20.032 stored, and the same component
    without the sweep in another design of the file differs as much); PKCell 1200mAh
    Battery v1 of `Air_Quality_Sensor_Assembly.f3z` (1095 and 1459; SolidCraft does not
    build its Fillet1).
  - **Along an edge of a body, a part of it** (`solid.sweep` has no parameter for a part
    of a path, so the path is an arc drawn in a sketch of its own in the circle's plane:
    the edge's arc cut to the shares, "The distances"): `6-12 Example File.f3d` (Sweep1 a
    join, 0.75 and 0.75) gives exactly its stored solid, the whole history with it. In
    `8-2 Sample File.f3d` the bodies after Sweep1 are those the file keeps of that step
    (28656.9725 mm³, 14360.5587 mm², `tools/fusion_depart.py`); SolidCraft does not build
    the fillets that follow (Fillet1 of six edges: "Unable to Process Rollover"), so the
    component stays its exact solid, as do `8-3 Sample File.f3d` (the same) and `6-12 END
    File.f3d` (its `Fillet1 (2)` and Fillet4 are not built).
  - `3-8 Sample File.f3d` (Cord, 7805: a spline of a sketch, the bytes that were never set):
    its stored solid within that solid's tolerance (0.0096 mm).
  - **A face as the profile** (`5662F619`): the six links of `ArmBot v1.f3d`, each of the
    face at the end of the component before it (`base_link`, then the link before) and
    along a sketch of the root component: exact, all six.
  - **Cuts**: `base` of `macro keyboard v2.f3z` whole (above); by the file's own steps
    (`tools/fusion_depart.py`) `z_tensioner_bracket_a_x2.f3d`, `Y Idler`, `[a]_y_endstop_pod`
    and `locker-test`, whose fillets and chamfers SolidCraft does not build (REFUSALS.md). Not
    measured: `Tool_DCET0702V3L-SN v0` of `the-circuit-graver-ii v42.f3z`.
- **Open**: what a0 = 0, K, b1 and b2 say; the object `B3E4AB56`; the rail distances; which
  end of the path Along counts to; a share of a sketch's path (all six sweeps of `MGB_3.f3z`
  have a rail) or of a closed one (`Annelise.f3z` 31795: 0.18 and 0.18 of 28 edges, splines
  and ellipses of the ratio 0.996 among them); a path in space (`Rover_Full.f3d` Sweep7); a
  twist; the copies of 240 bytes; the vector when
  it is not the sketch's normal; why `5906 Proto Doubler PiCowBell` 5785 is in no feature
  list. A lead that was compared and not used as a source: issue 20 of this project's
  repository describes the same header on a sample of its own (a u32 0 or 3 where K
  stands, the kind 2 "square to the path" and 1 "parallel to itself", a path of eight
  edges each a `5662F619` with a `C46D3EEB` copy and a recipe of four faces: the two the
  edge lies between, then those at its ends). The recipes of our corpus were not read
  against that.

#### ContourFlange

`7AFA0A65` (`ContourFlange`), 86 objects in 4 files: `FlangeCutter.f3z` (issue 16's file),
`sheet metal v1.f3d`, `Motor design v3.f3d` and `Teaching+Wall+IND (1).f3z`. Fusion's Flange command makes it in
three forms: a flat sheet from closed profiles, a bent sheet along an open profile, and flanges
along the edges of a sheet. Class versions 4 (streams of version 5 and 7), 6 and 7 (stream
version 8). From offset 19 (**new** = class versions 6 and 7 only):

| Bytes | Content |
|---|---|
| u8 0, u8 P | P = 1: properties follow, as an extrude's |
| u8 1, u32 kind | 4 makes a body, 1 adds flanges along edges |
| new: u32 1 | |
| u32 n, n × (u64, u64) | tags and ids of what was picked; along edges only |
| 9 bytes | flags, 0 in most. **[5] = 1**: an open profile goes its distance to both sides of its sketch (5 of the 6 open ones). **[7] = 1**: the thickness goes against the direction that follows (6 of 33 flat sheets: `Base Swivel`, the Monitor Swivels, `EnclosureCover`, `Y-AxisLimitSWFlag-HomeSide`, object 452530). **[8] = 1**: the thickness lies half on each side of the sketch (one flat sheet, `Gusset (1)` of `FlangeCutter.f3z`, object 354532: 3.556 mm, the body the file keeps of that step has y 1821.84 to 1825.4, its sketch lies at 1823.62) |
| 3 doubles | the direction of the thickness of a flat sheet |
| u8 0, reference | item of the distance of an open profile |
| u32 | bend position of a flange: 1 outside the edge's material, 2 inside, 3 the bend starts outside. 1 without edges |
| u32 n, n references | the sides `4A557CE2`: one for each edge, each with a holder `2CA5A1CD` of it |
| reference | `E75C86D6`, which holds the sheet metal rule `B42ED662` |
| u32 | where the height is measured from: 1 the inner faces, 2 the outer |
| 2 references | items of the angle and the height |
| u32 form | 1 closed profile, 2 open profile, 4 edges |
| null; new: double 0, null | |
| reference or null, double | `CAA55628`; a thickness in cm that may be out of date: the rule's is the one in force |
| u32 0 or 2; new, when it is not 0: u32 0; new: 2 bytes 0 | not explained |
| u32 n, n × (reference, u32) | faces `C46D3EEB` |
| u32 n, n references | holders `2CA5A1CD` of the profiles |
| kind 4 | the lists of bodies as an extrude's ("The bodies an extrude or a revolve acts on") |
| kind 1 | 18 bytes, u32 n and n holders, a GUID |

- The angle is signed: a negative one bends to the other side of the sheet (`FrontMount`
  EdgeFlange2, exactly the stored solid). An angle of 0 goes on in the plane of the sheet
  (`ClampGuard` EdgeFlange3).
- A side `4A557CE2` with three holders and two items takes a part of its edge (two of the sides
  of `EndCover` EdgeFlange2, object 60319). How the items say which part was not looked at.
- **The rule** `B42ED662`, from offset 19: bytes `00 00`, u32 3, then as (string expression,
  double value in cm): bend radius, relief width, relief depth, relief remnant; u32 0; the
  3-bend value; in newer files identifiers of nothing (three to five, each u32 36 and 36 ASCII
  bytes); u32 bend kind (6 with a K factor, 0 without); u32 5, 4 or 3 (not explained); the
  corner relief; what the next table says; the rule's name; the gap; the thickness.

  | Bend kind | Build in the rule's header | Behind the corner relief |
  |---|---|---|
  | 6 | all | the K factor, a double |
  | 0 | `1700000040004c2a` (`FlangeCutter.f3z`) | u32 0, no K factor; behind the reference to `7A6A3D31` one more, to `B4439D38` (a lead: the K factor may be there) |
  | 0 | `1400000040003c2a` (`KOEGlike__hackxpansion` `Main.f3z` 3225) | u32 0, the K factor 0.44 |
  | 0 | `160000004000b828` (`Teaching+Wall+IND (1).f3z` 34809) | the K factor 0.44 |

  All rules of kind 0 have class version 1, stream version 8 and five identifiers. Only one of
  the three ways leaves a name, a gap and a thickness that read. In every sample radius, relief width and 3-bend value are the thickness, the relief
  depth half of it, the remnant twice, the corner relief four times it.
- **Where two bends meet at a corner** the gap goes on as a slot through both bends, closed by
  one face where the sheet begins (read off the stored solid of `Angle_Adjustable_Support v11`:
  a slot 1.18745 mm wide, the rule's gap).
- **An open profile picked as one chain**: its holder has one selection `9FAA93B5` ("Sweep", "The
  path"). Both flanges of `Plinth Foot` in `Teaching+Wall+IND (1).f3z` (34811, 34952).

#### Unfold and Refold

One of each in the samples, in `sheet metal v1.f3d`: Unfold1 709, Refold1 1335 and the group 791
round them. References are written with the class they lead to.

**Unfold `EC187027`**, class version 0, from offset 19:

| Bytes | Content |
|---|---|
| `00 00`, u8 1 | taken as "all bends": the holder that follows lists every one |
| reference `2CA5A1CD` | the bends: 14 selections of faces, the inner and outer face of the 7 bends |
| reference `E75C86D6` | holds the sheet metal rule `B42ED662` |
| reference `2E3AC990` | |
| reference `2CA5A1CD` | one selection: **the face that stays where it is** (713; copy 1417, number 159, a face of a whole body in the plane z = 1.5) |
| the lists of bodies as an extrude's | nothing made, nothing used, one holder with one selection `9716F783` of the body |
| s16 GUID, 3 bytes 0, u32 20, references, name, ... | as an extrude's; the last reference is the component's item list |

**Refold `483D584F`**, class version 1, from offset 19: `00 00`; the holder `2CA5A1CD` of the body;
the rule holder `E75C86D6`; the lists of bodies, whose holder is that same one; the rest as the
Unfold's. It names no face.

**The group `99F375B3`** (class version 0, 232 bytes) from offset 19: `00`, the property
`UnfoldRefoldGroupMode`, u32 11 and a reference to each member (Unfold, three
sketches, three extrudes, three mirrors, Refold: 709, 814, 890, 933, 980, 1038, 1115, 1162, 1245, 1288
and 1335). It ends with a reference to `FA21074E`, which leads to the root component, not with
an item list. In the feature list it stands in front of its members, which the list holds too.

Checked by building it in SolidCraft: the flat sheet has the file's box (±94.7858, ±57.3929, 0 to
1.5 mm) with K 0.44 and the picked face in its place, and the cuts made in it take the same volume.

#### Pipe

`73615646`, 69 objects in 24 designs, class version 2 in all. A round (or square, or
triangular) section along sketch curves, without a profile sketch. The record from offset
19, read so in all 69:

1. `00`; a byte F, F = 1: the number of named values, as an extrude's.
2. **A byte: hollow.** 1 a tube, 0 a bar. `Design 3 v1.f3d` 323 has 1, SectionSize 10 mm and
   SectionThickness 1 mm, and its stored solid has cylinders and tori of the radii 5 and 4;
   `3-9 Sample File.f3d` 795 has 0 and is a bar of 10 mm diameter.
3. **u32 the operation, as an extrude's**: 4 a new body, 1 join, 2 cut.
4. Two bytes: `01 01` in 66, `00 01` in three of `EnderWire-Open-Initial.f3z` (1002, 5202,
   5252): not explained.
5. Eight references: **the AgainstDistance item, the AlongDistance item**, a `9414C87F`
   (what it holds is not known), **the SectionSize item, the SectionThickness item**, a
   null, **the holder `2CA5A1CD` of the path** (its selections as a sweep's path: 1 to 6
   `5A1BF548` of sketch curves), and behind it:
6. **u32 the kind of the section**: 0 round, 1 square (all pipes of the component `body
   chassie v5` of `entire assembly v5.f3z`, whose stored solid has 432 planes and no other
   face); 2, by the menu the triangle, was not seen. A u32 0.
7. The lists of bodies, as an extrude's.

- **SectionSize is the outer diameter, SectionThickness the wall.** A bar has a thickness item
  too, a quarter of the size (10 and 2.5 mm, 22 and 5.5, 0.5 and 0.125): the dialog's value,
  which says nothing of the body.
- **The distances** are shares of the path as a sweep's; the pipe stands at an end of its path.
  Along 1 with Against 0 in most, Against 1 with Along 0 in `Powersports Water Pump
  Assembly.f3d` 16900, Along 1.217 in `single chanel assmebled (spring).f3z` 2966.
- **Checked by the solids** (SolidCraft 0.68.0, `solid.pipe` along the whole path): `Design 3
  v1.f3d`, whole file, exact. Its path bends with a radius of 3.5 mm, less than the tube's 5:
  the stored solid is the bar less the bore (803.94 mm³ of the tube alone); SolidCraft's own
  wall keeps 2.782 mm³ more there. `Wire` of `3-9 Sample File.f3d` (a bar along a spline)
  gives 6037.854 mm³, the section times the length of the path; the stored solid is an
  approximation of it (one spline wall, tolerance 0.0059 mm, 6034.387 mm³), and equals it
  within that tolerance. `Canopy Hoop Grab Handle v0` of `OpenHornet Canopy Bow.f3z` (a pipe,
  then extrudes and fillets): exact, built alone.
- **Open**: the flags `00 01`; how a square section is turned about its path; a part of a path. A closed path is
  taken as the whole of it (12 files, `3102 Mini Joystick.f3d` among them; none opens whole).
- **A path in space**: two of the four pipes of the component `spring` in each of the three
  files of `github/liangy10__APP2/` run along one spline `D82E012F` of a sketch whose control points
  stand at different heights over the sketch's plane: Pipe1 (1901) along 1363, Pipe4 (2966) along
  2927. Both have degree 5, ten control points, weights 1 and even knots (0 six times, 0.2 to
  0.8, 1 six times). The selection's copy `2319971D` (1935, 3004) holds the same curve in the
  component's coordinates. These six are all the pipes of the corpus with a path in space. The
  sweeps with one are 12, all in `helicopter-gearbox/MGB_3.f3z`: single lines, each with a
  guide rail. (Files over 40 MB were not counted, here and below.)
- **A share above 1 runs on straight past the path's end**, along its last direction, by the
  part above 1 of the path's length. Pipe4 has Along 1.217 on a path of 1.5797 mm; the
  stored solid goes on behind the spline as a cylinder of radius 0.25 whose last circle stands
  0.3428 mm from the spline's end, 0.217 of that length. The other pipes whose two shares
  were read have 0 and 1 (45) or 1 and 0 (8); of five one share was not read.

#### Loft

`B6678572`, 83 objects in 53 designs of 41 files, every one in a feature list; class version
9 (78) and 7 (5: `2-14 Sample File v1.f3d` 474, `2-15 Sample File.f3d` 905, `Halo Controller
v137.f3d` 689281 and 698940, 45223 of design `…f98379937b` of `Halo Assembly.f3z`). A body
through sections in their order: each section is an object of its own that names what was
picked for it. Samples walked: `Design 15 v1.f3d` 1294 and `Design 16 v1.f3d` 531
(`github/Ahmedshaikh77__Fusion-360/Basic Designs/`), `FanBlades.f3d` 464,
`BiomecanichalLegProsthesisPrototype_Version2.f3d` 407 and 2153, `CUBIC TORCH v11.f3d` 2679,
`TinyEngineerHalloween.f3d` 5111593 and 5116066.

- **Header, a fixed sequence of fields** from offset 19 (all 83 parse so, to the end of the
  lists of bodies, and every reference is of the class named):
  1. `00`; a byte F; when F = 1 a u32, the number of named values, as an extrude's (F = 0 in
     18, F = 1 with the count 0 in 65).
  2. Four bytes f1 f2 f3 f4; **class version 7 has three** (no f4). `01 01 01 01` in 73,
     `01 01 01` in the 5 of version 7.
     - f1 and f2 are 1 in all.
     - **f3 = 0: a surface body**, in `Design 16 v1.f3d` 531 alone, the one loft whose
       sections are single sketch curves; byte 7 below is 0 there too and nowhere else.
       The design's blob holds one body that is not closed beside its solid. Its four
       sections are a line each, 70 mm long, at x = 0, 75, 175 and 250 mm; each of its two
       rails is a line, a spline and a line of one 3D sketch, in a plane of its own that is
       not its sketch's.
     - f4 = 0 in 4: `prop_v1.f3d` 48678, 93780 and 169512 (not its 8983) and
       `kbd67-case-minimalist-v7.f3d` 323694, all with rails. What it says is not known
       (whether tangent edges are merged or kept, by the dialog's choices).
  3. **u32 the operation, as an extrude's**: 4 a new body (29), 1 join (38), 2 cut (15), 3
     intersect (1: `kbd67-case-minimalist-v7.f3d` 403025).
  4. A byte 0 (or a null reference: one byte either way); i32 -1.
  5. **The end condition of the last section** ("The conditions" below).
  6. **u32 count and that many references to holders `2CA5A1CD`: the rails**, one holder for
     each. None in 68, 1 in 1 (`2-15 Sample File.f3d` 905), 2 in 8, 3 in 5, 19 in
     `kbd67-case-minimalist-v7.f3d` 323694. A rail's holder has one selection `5A1BF548` of
     a sketch curve (pick `E2CEFD18`) in 45, three of them in the two of `Design 16 v1.f3d`,
     and a selection `5662F619` in the first rail of each of the four of `prop_v1.f3d`.
  7. A null reference (all); a byte, 1 in 82 and 0 in `Design 16 v1.f3d` 531 (with f3); **u32
     the number of points mapped by hand** (0 in 81; 4 in `CUBIC TORCH v11.f3d` 2679, 2 in
     object 23530 of design `…c91e812d` of `CNC-Router v34.f3z`: "A section" has them).
  8. A reference to an object `B0387387` (all; class version 0, about 129 bytes: `00 00`, a
     reference to the loft, u32 1, a reference to a copy `C46D3EEB`, a state and messages,
     the loft again, an item list). What it holds is not known.
  9. **u32 count and that many references to the sections `2F3200BA`, in their order**: 2 in
     75, 3 in 6, 4 in 2.
  10. i32 -1; **the end condition of the first section**.
  11. The lists of bodies, as an extrude's ("The bodies an extrude or a revolve acts on"):
      three lists in 24, four in 59; a new body has its record in the list of made bodies
      (29 of 29), every other loft the holder of its participants (54 of 54), and four
      joins a body taken in whole.
- **A section `2F3200BA`** (176; class version 1 in 160, 0 in the 16 of older designs:
  the two Sample Files, the Halo files, `Case_Revision 1 v14.f3d`, design `…05206bfd` of
  `MOD_JOINT.f3z`),
  from offset 19: `00 00`; u32 count and that many points of three f64, cm (their
  coordinates: below); in class version 1 a u32 count and that many entries; a
  reference to the loft; a reference to the section's holder `2CA5A1CD`; **u32 the kind of
  what was picked**, which the holder's one selection bears out in all 176:

  | Kind | Sections | The holder's selection |
  |---|---|---|
  | 2 | 105 | `4BD53E5A`: regions of one sketch, as an extrude's profile |
  | 3 | 64 | `5662F619` with the lead `00 00 00`: a face of a body |
  | 4 | 3 | `5A1BF548` with a pick `D95DBAC0`: a sketch point |
  | 6 | 4 | `5A1BF548` with a pick `E2CEFD18`: one sketch curve (all in `Design 16 v1.f3d`) |

  0, 1 and 5 were not seen. **The points and entries are the points mapped by hand**: none
  in 171 sections. `CUBIC TORCH v11.f3d` 2679 (a square of 30 mm to one of
  20 mm, 180 mm apart) has four in each of its two sections, as the loft's count says: the middles
  of the first square's sides, each with 0.5 on one of its four lines, and the second's
  corners, with 1.0 or 0.0 on its lines. The k-th points of all sections belong together: the
  body it adds is 105000.0 mm³ and 17673.768 mm², exactly the loft ruled between the squares
  from middle to corner (corner to corner it is 114000 mm³). **The points are not always in the
  component's coordinates**: there the sketches give (-5, -10, 80) mm for the point stored as
  (-55, -10, 60), all eight turned by half a turn about y and moved, as one; the curve's id and
  the parameter give the place. An entry is an f64, the place on a curve by the curve's own
  parameter, a u32 J (1; 2 in one entry of `CNC-Router v34.f3z`) and J records of 40 bytes
  that name the curve as a piece of a profile does: u32 3, u64 the curve's id, u64 a second
  id or 0, three u32 (`1 1 1`; `1 3 4` in the second record of that entry), 8 zero bytes.
  The point section 5116075 of `TinyEngineerHalloween.f3d` has one point and no entry, the
  point picked, (0, 0, 13) mm, while its loft counts 0; the two point sections of
  `MOD_JOINT.f3z` have none.
- **The conditions.** A block is: u32 A; in class version 9 a u32 0; a reference; u32 C; a
  reference. C says which parameter items `D91D429C` the two references are:

  | C | References | Lofts (last section / first) | |
  |---|---|---|---|
  | 0 | null, null | 81 / 79 | nothing asked of the end |
  | 3 | the TakeOff Angle item, the Weight item | 1 / 3 | at a section of sketch regions: the dialog's direction |
  | 1 | null, the Weight item | 1 / 1 | at a section that is a face: tangent to it, by the look |

  The items' role names say which block is which: the block of field 5 has `End TakeOff
  Angle` and `End Weight` (`FanBlades.f3d` 464: 0 deg and 1, its second section a sketch),
  the block of field 10 `Start TakeOff Angle` and `Start Weight`
  (`BiomecanichalLegProsthesisPrototype_Version2.f3d` 2153, a sketch to a face: `Start
  TakeOff Angle` 0 deg and `Start Weight` 2 with C = 3 in field 10, `End Weight` -0 with C =
  1 in field 5; `kbd67-case-minimalist-v7.f3d` 323694, a face to a sketch: `Start Weight`
  1 with C = 1). C = 2 was not seen. **A is 0, or 6 in both blocks** of every loft with rails
  (15) and of `kbd67-case-minimalist-v7.f3d` 403025, which has none (three faces, the one
  intersect): not explained.
- **The forms** (R a section of sketch regions, F a face, P a point, C single curves; plain:
  no rail, both conditions 0, no mapped point, every flag 1):

  | Sections | Beside them | Lofts | Designs | Files | Operations |
  |---|---|---|---|---|---|
  | F, F | plain | 22 | 16 | 13 | join 21, cut 1 |
  | R, R | plain | 20 | 18 | 13 | new body 11, cut 5, join 4 |
  | R, F | plain | 9 | 5 | 4 | cut 7, join 2 |
  | F, R | plain | 5 | 4 | 3 | join 5 |
  | R, R | 2 rails | 5 | 4 | 3 | join 3, new body 2 |
  | R, R, R | plain | 4 | 4 | 4 | new body 3, join 1 |
  | R, R | 3 rails, f4 = 0 | 3 | 1 | 1 | new body |
  | R, R | 3 rails | 2 | 2 | 2 | new body |
  | R, P | 2 rails | 2 | 2 | 1 | cut |
  | R, R | 4 mapped points; 2 | 2 | 2 | 2 | new body; join |
  | R, R | a direction at the last section | 1 | 1 | 1 | new body |
  | R, F | a direction at the first; and a tangent at the last | 2 | 2 | 2 | new body; join |
  | R, P | plain | 1 | 1 | 1 | new body |
  | R, R, R | 1 rail | 1 | 1 | 1 | new body |
  | R, R, R, R | a direction at the first | 1 | 1 | 1 | new body |
  | F, F, F | A = 6 | 1 | 1 | 1 | intersect |
  | F, R | 19 rails, f4 = 0, a tangent at the first | 1 | 1 | 1 | new body |
  | C, C, C, C | 2 rails, f3 = 0: a surface | 1 | 1 | 1 | new body |
- **Checked by the solids.** The bodies the file keeps after each step of a component's
  history ("The history behind the model", `--history-steps`) say what Fusion builds from
  the sections; SolidCraft's `solid.loft` of the
  same sketch regions, alone as a new body, was measured against them:

  | Loft | Sections | The file's body | SolidCraft's |
  |---|---|---|---|
  | `Design 15 v1.f3d` 1294 | 2: a circle and a circle | a cone, 62262439.4 mm³ | the same |
  | `BiomecanichalLegProsthesisPrototype_Version2.f3d` 407 | 2: three lines and two arcs each, tangent | two planes and one spline face of degree 3 by 3 around the whole section, 1374580.22 mm³, 83168.724 mm² | 1374550.92 mm³, 83167.874 mm²: -0.0021 % and -0.0010 %, the same box |
  | `Casing.f3z` 346411 | 2: a ring between two circles each (r 13.5 and 14, r 10.5 and 11, 3 mm apart) | the full frustum r 14 to r 11, 1479.69 mm³ | the hollow one, 115.45 mm³ |
  | `2-14 Sample File v1.f3d` 474 | 3: a circle, a circle, a rectangle with its diagonals | 618966.334 mm³, 51522.441 mm² | 626366.276 mm³, 51530.018 mm²: +1.20 % and +0.015 %, the same box |
  | `Design 16 v1.f3d` 531, a surface | 4 lines, 2 rails | 1 face, 16737.203 mm² | `surface.loft` with the rails: 1 face, 16736.022 mm² (-0.0071 %) |
  | `butane torch v2.f3z` 1201 (join) | 3: splines and a line twice, a circle | the join adds 40557.53 mm³ | 41256.35 mm³ alone: +1.72 % |

  So: **a section's hole is filled**: the loft runs through the outline of the picked
  region, whatever lies within (the pieces object of a `Casing.f3z` section has one entry
  of two loops, and the body is solid; `Prusa Spool Holder Center Support` of
  `Prusawire.2026.R1_Modeled_Belts.f3z`, a join of two such sections, adds 3371.72 mm³ and
  1159.47 mm² in the file and in SolidCraft through the outlines, and so does its mirrored
  copy). **Between two sections of lines and circles the
  faces are the ruled ones** (a cone between circles); around a section of several pieces
  that meet tangent Fusion stores one spline face, an approximation. **Through three
  sections the surface is not the one SolidCraft builds** through the same regions ("Through
  three sections" below).
  **A face as a section**: `z_chain_guide.f3d` object 1070 (a cut from a square of 14 mm with
  corners of 2 mm radius to the circle of 11 mm that is the bottom of a hole) leaves
  6637.786 mm³ in the file and 6642.057 mm³ in SolidCraft, which pairs 8 pieces with one
  circle in another way (below); every other step of the part adds and takes the same. Its section's copy
  (counter 113) is record 44, a root face of a whole body with the selection's one tag; the
  copies alone under that tag (records 40 and 41) have one tag more and are of later picks.
  `VacuumCleanerNozzle.f3d` object 515, face to face (tags (`2`, 301) and (`1`, 305), root
  faces 19 and 18, both of whole bodies): the part ends at a shell SolidCraft refuses.
  Not judged: `door_hinge_x4.f3d` 6725 (a cut, two arcs each: no body behind the step to
  compare), `z_chain_lower.f3d` 24591 (a join, three regions to one: it overlaps what it
  joins), `Device Stand.f3d` 376 and `Robotito v3.f3z` 2492 (the body is moved into another
  component), `ptfe_plate.f3d` 22946 (a cut whose second section has a circle within:
  SolidCraft builds it, but not the fillets in front of it). `entire assembly v5.f3z` 2476
  names a curve (218) its sketch no longer holds.
  **A circle and an outline of several pieces** (`z_chain_guide.f3d` 1070, `VacuumCleanerNozzle.f3d`
  515): one spline face around the whole section, whose lines along the loft join the points at
  the same share of the length of both outlines. The shares count from the point where the last
  section's outline starts and the point of the first section nearest to it. Seen in the spline
  face of both files, and by the volumes of SolidCraft's loft with connectors at those shares:
  `z_chain_guide` 6642.23 mm³ with one at each of the 8 joints, 6637.774 with 24, 6637.4955 with
  64 (the file: 6637.786); `VacuumCleanerNozzle` 44799.78 without, 44995.3 with 28 to 32 (the
  file: 44993.066). Two files are all there is: where the shares start for outlines that are not
  symmetric is not proved.
- **Through three sections** (`2-14 Sample File v1.f3d`: circles at z = 0 and between, a
  rectangle on top; from the stored spline faces): along the loft every curve is the parabola
  through its three section points, written as a cubic, with the middle section at one
  parameter T = 0.6611984772770515 for the whole loft. Around, each side of the rectangle has
  one arc of the circles, from corner to corner: along the sides whose arc is 81.8° the angle runs
  linearly with the place on the side; on the 98.2° arcs it is φ(s) = (h − b) s + b s³, s from
  -1 to 1, h the arc's half angle (49.09°), b = (k − h) / 2 with k the neighbour's (40.91°), so
  that its slope at the corner is the neighbour's. The volume computed from this is 618998.05 mm³
  against the stored 618966.33. **Open: the rule for T.** The chord's share below the middle
  section is 0.6496 at the corners and 0.6611 to 0.6622 as an average around, by how it is
  taken; no average tried gives T. The angle map has this one sample.
  SolidCraft's surface is a parabola too, with its middle section near 0.6354.
- **A direction at an end** (`FanBlades.f3d` 464: 3 and 4 arcs 20 mm apart, `End TakeOff Angle`
  0, `End Weight` 1; 28340.92 mm³, 8130.84 mm²): the sides are cubic along the loft. The corner
  curve has the control points P0, P0 + (2/3 of the way across, 1/3 of the way up), (P1's place
  across, z 9.6755) and P1: straight at the free end, square to the section's plane at the
  other. Which length the weight 1 stands for is open.
- **Rails to a point**: the two lofts of `MOD_JOINT.f3z` with a point and two rails (3722 of design
  `…05206bfd`, 41988: tooth gaps of bevel gears, cuts, repeated round the axis 32 times) have
  one straight sketch line each as a rail, from the outline to the point, which is a line of
  the cone already. SolidCraft's loft of the section to that point takes 22.30 mm³ for a tooth where
  the file's steps take 24.29; why is open.
- **A section that is a patch**: the last section of the loft 578 of `BiomecanichalLegProsthesisPrototype.f3d`
  is the spline face of a SurfacePatch (`BF77AE1A`, object 398) over a closed spline that
  lies in no plane (z -0.97 to 7 mm).
- **Open**: f1, f2, f4 and the byte of field 7; A; whether a rail's holder is a rail or a
  centre line (no field was found that tells them: the one loft with a single rail,
  `2-15 Sample File.f3d` 905, has nothing the others lack); a closed loft (no field varies
  that could say it: the byte of field 4 and the null of field 7 are 0 in all); C = 2 (the
  dialog's curvature, by the look); how the regions of two sections are paired where no
  point is mapped (nothing of it is stored); `B0387387`; the three u32 of an entry's record.
- **Ruled out**: a count of sections in the loft's head (the sections stand behind the
  rails, field 9); a section that holds its geometry (it names the picked objects only, and
  points only where they were mapped by hand); one layout for both class versions of the
  loft (version 7 lacks f4 and the u32 0 of a condition) and of a section (version 0 lacks
  the entries).

#### The bodies an extrude or a revolve acts on

Directly behind the list of the profile's holders stand lists (u32 count and that many
references) up to an s16 GUID and three bytes 0. Read so in 11731 extrudes and revolves
with four lists and 4711 with three, every one whose profile list is read (80 extrudes are
not). With four the first is empty in every object; a design has the same number in all its
extrudes, and in all its revolves. The class version does not tell the number (extrudes of
version 8 have either): the GUID, u32 36 and UTF-16, ends the lists. The last three are:

1. **the bodies the feature makes**: body records `D26351F0` whose maker is the feature
   itself (5771 of 5771). A new body has one or more (4695 of 4697) and the other two lists
   empty. A cut (87), a join (31) or an intersect (1) can have them too: the pieces it
   splits a body into, beside the body it split (inferred; `Slider_bottom.f3d` extrude 980
   cuts 307 and makes 1027 and 1032);
2. **the bodies it takes in whole**: body records, only in joins (294);
3. **the bodies it acts on**: no or one holder `2CA5A1CD` ("Combine") with one selection
   `9716F783` for each participant body, the survivor and the bodies of list 2 alike.

| Operation | Features | With the holder | One participant | More | Bodies in list 2 |
|---|---|---|---|---|---|
| 1 join | 4906 | 4899 | 4532 | 367 | 497 |
| 2 cut | 6815 | 6739 | 6549 | 190 | 0 |
| 3 (intersect) | 24 | 23 | 22 | 1 | 0 |
| 4 new body | 4697 | 0 | | | 0 |

- **List 2 is what a join used up** (proved on the stored bodies). Every one of its records
  is also named by list 3 (294 of 294 joins) and has the byte "gone" ("Combine") in 497 of
  497. `Design 10 v1.f3d`: revolve 848 acts on 403, 824, 829, 834, 839 and uses up the last
  four, made by revolve 762: of the five stored bodies these four are the surplus ones
  ("Revolve"). `Design 18 v1.f3d`: extrude 582 acts on 317, 571, 576, 581 and uses up the
  last three, made by extrude 515. `Design 1 v1.f3d`: extrude 466 uses up 465. After a
  circular pattern: `Rudder.f3d` extrude 665 acts on 477 and uses up the five copies 557 to
  577.
- **A join of an extrude's own bodies** (`issue-18-plant-platform/Plant Platform.f3d`, the
  fixture `tests/fixtures/fusion/Plant Platform.f3d`).
  Extrude 940 (new body, two regions of sketch 206 on either side of a third, 2.5 mm) makes
  the records 978 and 1189. Extrude 979 (join, the region between them, 5 mm) has 1189 in
  list 2, and its holder 1197 names 978 and 1189: 978 is the survivor and holds both lumps
  from there on. Everything behind names 978 alone: the face selections of sketch 1627, the
  cut 1902, Chamfer 1222, the holder 1371 of C-Pattern 1363, and Combine 1500, which takes
  it as a tool. The stored bodies agree: 1189 (key 78) is one lump, 6 faces, every tag of
  940's operation 301 (texts 1, 2, 3, 5, 6, 9), 174.04 mm³, x 0 to 5.69 mm; 978 (key 77,
  as the Combine took it) spans both lumps, x −16.62 to 5.69 mm, 42 faces: 9 with 301, 6
  with the join's 303, three of them with both (a face of the body grown into one of the
  join: the bottom plane, texts 1 and 1, and the two walls, 5 and 6, 3 and 4), 2 with the
  cut's 321, 28 with the chamfer's 305. So where a
  join takes every other body of an extrude into one of them, which record was which lump
  no longer matters for what follows.
- **Which record is which lump**, of an extrude that makes new bodies, one for each entry of
  its pieces `0D57BD2F`: list 1 stands in the order of the entries put through a fixed
  shuffle. Take the entries from the last to the first; twice in a row, take every second
  one of the row and then the ones left out from the back; turn the row round. For each place
  of list 1 the entry is then, for 2 bodies 0 1, for 3 0 1 2, for 4 1 2 0 3, for 5
  2 1 3 0 4, for 10 7 3 0 4 8 6 2 1 5 9, for 13 10 6 2 1 5 9 11 7 3 0 4 8 12.
  **Runs**: ids made in one go rise by the same step (mostly 5). Where they rise by another
  one, the bodies behind were added by an edit: each run is shuffled by itself, over entries
  that go on counting (`Air_Quality_Sensor_Assembly.f3z` 18822: 18875, 18880, 18885, 18890 |
  18911; `CNC-Router v34.f3z` 34926: four and four, the ids 58610 apart). Ids that do not rise
  from first to last are one run (15 extrudes; `DIY_Electronics_Cabinet_v68.f3d` 143947: 7
  bodies, all 7 agree).
  **Evidence**: the box each stored body has in the plane of the sketch against the box of each entry,
  told where one entry fits it alone (over 0.9 of both, the next one 0.02 worse). Over the 213
  different extrudes with as many entries as bodies: 540 bodies agree, 5 do not, among them
  one extrude with 45 bodies, one with 13 and 12 of them told, six with 10. The five: `vz200.f3d` 52661
  and `hitbox_shell` 4462 (one of 10 each), `Rover_Full` 31089, `Air_Quality_Sensor_Assembly`
  15549 and `CNC-Router v34` 217 (one of 2 each); in the last four another body has the same
  place, so the body is probably one that was changed or moved later. Not looked into further.
  In `Plant Platform.f3d` (above) 1189 is entry 1, as the rule says.
  **Not covered**: pieces with more or fewer entries than bodies (`tangletron-3000.f3z` 24227:
  3 entries, 2 bodies; its Combines 2 and 3 name both as tools, so the order does not matter),
  the letters of a sketch text (`Prusawire Supplemental Badge (Combined)` 361: four letters,
  bodies 521, 526, 531, 536, of which Emboss 16615 and RemoveBody 18089 name 521; all 24 orders
  tried, and in each SolidCraft refuses its Extrude5, a boolean), a profile of several pieces
  objects, a revolve, the pieces a cut or a join leaves, a pattern. A lead for those: the texts of the faces' tags of one operation (a
  number each); in `Plant Platform.f3d` the faces on the two circles both regions share have the
  same text in both lumps (3 and 5), those on the lines differ (6 and 9 in 1189's lump; 8 in the
  other for the one that is left). The rule from the text to the sketch curve is not looked for.
- **The blob still lists those bodies**, as it does a Combine's tools: 494 of the 497, in
  123 designs of 91 files. Not every one is a solid (`Slider_bottom.f3d`: three bodies
  listed, two solids).
- **Such a body is stored as it was when the join took it in**, and what came later is
  not in it. For 322 of the 494 the survivor is still there in the same component, for 170 it
  is gone later itself (mostly moved into a new component by ComponentFromBodies: the used-up
  body then lies in that component's body, `cable drag chain`), for 2 it is of another
  component (`Air_Quality_Sensor_Assembly` join 12397). So the body need not lie in a
  remaining body of its component: of those measured in SolidCraft, 51 do not or not wholly,
  nearly all with a later cut, fillet, chamfer, hole or split (`Slider_bottom.f3d` 4313 to
  99.76 %, a chamfer and a fillet after the join; `3102 Mini Joystick.f3d` 9207 to 97.85 %;
  `case bottom - F3Z.f3z` 20 to 0 %, six cuts and a Split after). Leaving out every one would
  take the last solid of 11 components.
- **The survivor** is the participant that is not in list 2, not the first by position: of
  224 joins that leave one, it is first in 191, last in 31, between in 2. Some joins
  leave two or more (24 with one record in each selection: `EnderWire-Open-Initial.f3z`
  4177; `Left Finger BioMech Prosthesis V2 beta.f3d` 29818), and 81 with several
  participants use none up: a join need not make one body of them.
- **A join that makes a body** (list 1): from a region that touches none of its participants,
  also when it touches another body. `case bottom - F3Z.f3z` Extrude36 (9142): two pins across
  the gap between the halves 1282 and 8533 of a Split, both ending on 8533; it names 1282
  alone. One pin joins 1282, the other starts 0.01 mm beside it and is the body 9185 of list
  1, which Extrude37 (9186) takes into 1282; 8533 stays as it is (the bodies kept of steps 51
  to 54). 21 joins of 19 components in 14 files have a list 1 (counted without three files that
  are not read in 200 s: `DECODE_Differential_Turret`, `Left Finger BioMech V2 beta`, `vz200`). Two forms:
  - **Beside participants**: `xy_joints.f3d` 13231, `SINGLE Encoder.f3d` 7866,
    `TinyEngineerBellButton.f3d` 5278734 (`ActionEmblem`, a base body and six pieces that a
    later join connects), `3D Printable Radial Engine` 1219 (`Crankcase body`: participants 1404
    and 512, made 1286, which RectangularPattern 1501 names and RemoveBody 1468 takes out).
  - **No participant**: every selection of list 3 names no body record, list 2 is empty. The
    body it was drawn to join is not in the file any more; the join made its bodies alone.
    `MGB_3.f3z` 95109 (`planet 4 v2`: the first feature with a body), `Arms_Body` 139662,
    `vz200.f3d` 51223, `DUAL Encoder.f3d` 4430 (two bodies), `end effector v23` 101692, 111242
    and 62825 in its three copies.
  The holder of list 3 also refers to the feature itself and so to what it made: only the
  selections `9716F783` tell the participants.
- **Participants are a choice, not every body there is** (by the makers in the feature
  list, without the bodies used up before): where the component has several bodies at that
  step, a cut names some of them in 1921 and all in 52, a join 1678 and 110. Whether the
  user chose them or Fusion kept only those the feature met is not told by anything found.
  `Design 22 v1.f3d` extrude 1272, a cut through all both ways, names 902 alone.
- **Participants of another component**, or made outside the list: 619 cuts and 418 joins
  name at least one.
- **A selection names one body record** in 12487 of 12633. 117 name two to six, at least
  two of them still there at that step: a body and the pieces a feature split off it
  (`Slider_bottom.f3d` cut 868: 1032, 1027 and 307) or bodies joined since; which of them
  is meant is not read. 29 name none (`Monitor_5-Zoll.f3d` 960, `DUAL Encoder.f3d` 2629); a
  join among them made a body of its own (above). A cut among them can stand in front of every
  body of its component (the first three cuts of `SINGLE Encoder.f3d` and `DUAL Encoder.f3d`,
  two revolves of a component without bodies in `MGB_3.f3z`): it changed nothing, and SolidCraft refuses a cut with no body.
  The bodies it cut belong to features that are gone: the blob's steps 2 to 5 of `SINGLE Encoder`
  keep nine of them (y -123.5 to 4.5, none a maker in the list), four of which the file still stores.
- **The pieces of a cut**: a cut that parts a body leaves one piece the body's record and makes a
  record for each other, with the cut as its maker (`Iteration 1.f3z` Extrude4: the hub and the
  ring of `1st stage planet carrier`; `Case_Revision 1 v14.f3d` cut 32112 of 15264 makes 32161,
  cut 32165 of that makes 32214, Combine17 (32885) joins the pieces; the main component of
  `macro keyboard v2.f3z`: the cut of 2290 makes 63359). A Combine that cuts does the same.
  **Which piece has which record is in the blob**: the records' body objects are bodies of the
  `.smbh`, and the history behind the model ("The history behind the model") gives each as it was
  at the end of the step that made the new ones, also where a later feature used it up.
  `Spoon.f3d`, Combine1 is step 5: the target's record 562 is the piece of 275.51 mm³, the made
  record 593 the one of 6770.34 mm³. RemoveBody takes 562 out and Combine2 joins to 593, 9241.37
  mm³ in the blob, so it can be no other way round. **Neither size nor place tells, only the
  blob**: the record stays with the smaller piece there and with the larger one in `Design 7
  v2.f3d` (1105: 5726936.03 mm³, made 1136: 3924333.58). In `macro keyboard v2.f3z` 2290 keeps
  2860.55 and 63359 is made with 44426.06; a cut into three keeps 63737 with 0.36631 and makes
  67182 with 0.36631 (its mirror image) and 67187 with 1990.19. A revolve does the same: Revolve2
  (3129) of `Jig` in `Air_Quality_Sensor_Assembly.f3z` parts 1910 (4134.41 left) and makes 3194
  (435.65), which RemoveBody 3234 takes out.
- **A feature that names pieces of another component**: Scale 95709 of `planet 4 v2` in
  `MGB_3.f3z` names 100009 and 107244, made by extrudes of component 26, beside its own 109590.
- A Box and a Cylinder have the same lists ("Box and Cylinder").
- **No holder**: 76 cuts, 7 joins, 1 intersect (`Orbiter Toolhead Sensor Mount v3.f3d` 671,
  `z_carriage_front.f3d` 159924), some with bodies in the component, some without. Nothing
  says "all bodies"; what such a feature changes is not known. One case where it changes
  nothing: `MOD_JOINT.f3z`, design `ChefWrist`, component 27381 `6705-25x32x4`, a base feature
  of 48 bodies and the cut 52274 (Extrude3, its sketch 52219 also in the list of component
  11086). 17 of the 48 lie wholly in the volume it cuts (SolidCraft, given the cut without
  named bodies, removes them), and the file stores all 48. Three more cuts of that design have
  no holder (81083, 86779, 53415); they do not tell: no history SolidCraft builds has them,
  with them or without.
- The GUID behind the lists (zero but in 220 features of the list) names the command
  ("One command, one feature in each component"); it and the three bytes 0 tell no body.
- A hole's last holder is the same one ("Hole": the zero bytes in front of it are empty
  lists); its bodies were not counted.
- Open: the 117 and the 29 selections, the features without a holder; the
  longer list of ids some `9716F783` hold, which grows with the features that changed the
  body (a lead).

#### Fillet

`tools/fusion_history.py FILE --fillets`. 4340 fillets in 673 designs, class `A07D5F17`
versions 2 and 3. 41 designs hold nothing but sketches, extrudes and fillets (stream and
fillet class version: (8,2) 14, (4,2) 11, (3,2) 7, (5,2) 4, (8,3) 4, (7,2) 1).

**The fillet** from byte 19: u8 0, u8 flag, with the flag 1 a u32 0; u32 count of edge
sets (1 in most; 2, 3, 4, 5 and 7 are seen, 0 in 12 fillets); that many references to
`4A557CE2`; u32 0 (once 1); a reference (object 1 `2C54F6D6`, another object, or null bytes
that are not all zero); u32 count and references to the holders `2CA5A1CD`; s16 zero GUID;
a list of parts (holder, selections, items); s16 `Fillet`, the number (the name as for an
extrude), ...; a reference to `B7F34D7B` (the entities made). Read: the lead and the edge
sets.

**An edge set `4A557CE2`** is one radius with its edges. From byte 19, by class version:

| Version | Lead bytes | Then |
|---|---|---|
| 3 | `00 00 00 01 00 00` | holder, zeros, item `Radius` |
| 4 | `00 00 00 01 00 00 00` | holder, zeros, item `Radius` |
| 6, 7 | `00 00 00 01 00 00 00` | holder, zeros, item `Radius`, 8 bytes, item `TangencyWeight`, 4 bytes |
| 9 | `00 00 00 01 00 F 00 00` | as 6 |
| 10 | `00 00 00 00 01 00 00 F 00 00` | as 6 |

- The holder is a reference to a `2CA5A1CD`; the items are references to parameter items
  `D91D429C` (found by their class among the set's references; the parameter that names
  the item has the role). The 8 bytes between the two items are not zero and follow no
  pattern (not data by the look).
- **The radius** is the value of the parameter with the role `Radius` (cm), e.g. `d6` =
  `14.00 mm`, 1.4. `TangencyWeight` is `1` in every set of the 41 designs. Another value (15
  components of 9 files; not imported, below): 0.1 in 3374 of `Toy Car` (35 mm), 0.758567 in
  six sets of `circuit-graver`
  (3 mm), 0.759559 in 16011 of `Six Axial Cobot` (3.5 mm), 0.78418 in 5375 of
  `Prusawire.2026.R1_Modele` (2.216 mm), 1.21592 in 19709 of `CENTERSTAGE` (3.5 mm), 2 in 1026
  of `EnderWire-Open-Initial.f3z` (1 mm), 4247 of `CUBIC TORCH v11.f3d` (10 mm) and 43857 of
  `Main.f3z` (69 mm).
  **The weight t makes the round's section a conic**, with the two ends where the circle of the
  radius has them: as a rational quadratic arc its middle weight is t · sin(φ/2), φ the angle
  between its two tangents at their crossing (t = 1: the circle). Measured on the stored faces,
  splines: `Toy Car` 0.1 at 5 and at 35 mm, `CUBIC TORCH` 2 at 10 mm, `Six Axial Cobot`
  0.759559 at 3.5 mm, `wheel_mesh` 2 with a chord length (at an edge of 90° the ends are
  c/√2 = 1.414 mm from it for c = 2 mm, so the chord is from end to end).
- **F** is 1 in about nine sets of ten (version 9: 116 + 48 + 25 sets with 0 against more
  than 1850 with 1; version 10: 42 against 1291): the **tangent chain** (on by default in
  Fusion). One file shows 0 = off twice: Fillet7 of `rear_vertext_upper_brace.f3d`
  (`VoronDesign__Voron-Trident`; 3 mm, two edges, F = 0): SolidCraft refuses it with the chain
  and builds without it exactly the body the file keeps of that step (9334.87 mm³); its
  Fillet8 (3 mm, F = 0) takes 30.06 mm³ off without the chain, as the file's step does. In the
  other designs looked at the two are the same. Of the 41 designs two have F = 0 (designs 1 and 7 of `b5492214701c95e8efee`); design 1 gives
  exactly the stored solid with the chain and without (its edges have no smooth
  neighbours), and so do all 14 designs with F = 1 that build. Three more components with
  F = 0 give exactly their stored solids both ways: `Plug` of `Shifter_Cover`, design 2 of
  `Iteration 1.f3z`, design 0 of `RCM_f360_archive.f3z`; and so do 27 components with
  F, B and L of 1. The picks hold whole tangent chains at either value, so a file can
  carry every edge by itself. Versions 3 to 7 have no byte
  that varies in the lead.
- **The sets of one fillet are blended at once**, not one after the other in the list's order.
  Fillet1 of `z_joint_upper_x4.f3d` lists sets of 2, 1 and 2 mm: SolidCraft's fillets one after
  the other give the solid the file keeps of that step, 9497.268 mm³, with the 1 mm last, and
  9496.762 as listed; Fillet1 of `z_drive_retainer_a_x2.f3d` (7.1 and 1 mm) 35361.28 with the larger
  first, as the step, and 35314.49 the other way.
- **Of edges of one radius the hollow ones are rounded first**, whatever sets they are in and in
  whatever order they are listed. It shows where a hollow and an outer edge are nearer to each other
  than the radius, so that their rounds overlap. Fillet1 of `Hat` (`TinyEngineer.f3d`, four sets):
  6982.598 mm³ as the file's step 5 so, 6899 to 6961 in the other orders. Fillet1 of `Arm Steering
  left v26` and `Arm steering right v15` (`Full Kit Rev2 Assembly.f3z`; object 1615 on the left: one
  set, 1.25 mm, edges on steps of 2 and 3 mm): 1506.7717 and 1611.8686 mm³ as stored,
  1505.3574 and 1601.6557 with the outer edges first or all in one feature of SolidCraft's.
- **The chain does not always run on where the faces meet smoothly**: Fillet2 of `AC_Power EMI Filter
  v1` (`FlangeCutter.f3z`, 3.175 mm, 8 edges, F = 1) ends at the foot of the box's four upright edges;
  the 0.635 mm edges of the flange below, which run on from them, stay sharp in the file's step 29
  (97809.4552 mm³). The picks hold the whole chain, so they tell it.
- **A picked edge can stay sharp**: Fusion rounds the edges it can and keeps the others in the
  list. `door_hinge_x4.f3d`: Fillet3 (object 2376) picks two straight edges of 1.8 mm (selections 2385 and
  2389) that are sharp in the file's step behind it; SolidCraft refuses the fillet with them and builds
  the stored solid without them. Its Fillet1 has the chain on (F = 1) and leaves four edges sharp that
  run on smoothly. No byte found that tells such an edge: the edge set's lead is as in any other.
- **An edge that a feature before the fillet parted** is listed once for each of its pieces,
  each time with the same copy, the whole edge as it was before it was parted. Proved by Chamfer5
  of `ptfe_holder.f3d` (a chamfer's selections are the same): four selections of two edges, one of them
  parted into the pieces from 18 to 28.17 and from 29.66 to 34 mm, and what the file takes off, 232.2 mm³, is
  8 mm² along both pieces of both. So also in two components of `Motor design v3` (Fillet2),
  the `Minimalist Wallet` files (Fillet3), `front_idler.f3d` (Fillet12), `corner_ptfe_plate.f3d`
  (Fillet4, Fillet11) and `deck_panel_rear_m3` (Chamfer33). Which selection is which piece is not told.
- **Kinds by the roles of the set's parameters** (all 4340 fillets): `Radius` alone or
  with `TangencyWeight`: constant radius. `ChordLen` with `TangencyWeight` (lead
  `00 00 01 00 00 01 00`, the item first): chord length, 2 sets, both with another tangency weight
  than 1 (2880 of `Toy Car`, 7.071 mm, 0.1; 32817 of `wheel_mesh`, 2 mm, 2). `StartRadius`, `EndRadius`,
  `MidRadius`, `MidParams`: variable radius, 4 sets; in version 9 (sets 14435 and 16340 of
  `Motorcycle Suspension Linkage.f3d`) the lead is `00` × 5, `01 00 00`, then the holder,
  5 zeros, u32 n, n items `MidParams`, 4 zeros, u32 n + 2, the items `StartRadius`,
  `EndRadius`, n items `MidRadius`, 13 zeros, the item `TangencyWeight`: there 6 `MidParams`
  from 0 to 0.726268, both ends 0 in and the radii between 0.02 and 0.05 in. 13330 of
  `Prusawire.2026.R1_Modele` (version 10, 109 bytes) has the two ends alone, 3.65 and 1 mm.
  **Two ends alone, on a straight edge: linear in the length.** The face stored for 13330 is a
  cone (half angle asin 0.0749659) that touches as a radius from 3.65 to 1 mm does. One sample, in a
  component with other blockers: no solid confirms it.
  **With `MidParams`** (16340, `Flip Chip`, stored in three copies of the file): the edge is a closed loop
  of two lines (18.415 mm) and two half circles (15.028 mm along a cylinder of 18.177 mm
  radius), the parameters are shares of the loop's length (0, .113133, .226268, .5, .613134,
  .726268 with 0.508, 1.27, 0.508, 0.508, 1.27, 0.508 mm: the ends and the middle of each half
  circle), and the two ends' 0 is not used. The lines are constant. On the half circles the
  radius runs smoothly, the fall the mirror image of the rise; with g the share of the way from
  one parameter to the next, (r − 0.508) / 0.762 at g = 0.1, 0.2, ... 0.9 is .0014, .0222, .089, .208, .371,
  .556, .734, .8785, .969. **The law is not found**: not linear, not 3g² − 2g³ (off by up to
  0.08 mm), not 6g⁵ − 15g⁴ + 10g³, and not symmetrical about g = 0.5. No parameter at
  all (45 sets): 32 zeros, the holder, 15 zeros in version 10 (28 in version 9); the
  selections lead to `A9D2884D`, a full round, or to `DFE2F969`, a rule fillet (both below).
- **A full round: `A9D2884D`** (class version 0; 15 sets, e.g. 2030 and 2031 of
  `[a]_z_stop.f3d`), a pick that names a face and the two beside it. From byte 19: `00 00`, a
  reference to `128CC0A6` (its parts `4C687846`: two points of 3 f64, cm, and a reference to a
  face recipe `7ACC2A03`), u32 1, then the texts and the copies of a selection: three copies
  `C46D3EEB`. **The first is the middle face, the one the round takes away**, the other two the sides:
  the first alone meets both others in an edge, in `[a]_z_stop.f3d`, `corner_ptfe_plate.f3d`
  and `110mm_y_alignment_spacer.f3d`. The kept face of a copy is found by its number as a
  picked face's (below). No radius is stored: the round touches all three faces. Between flat
  faces with parallel edges, w apart, at the angles a and b inside the body, it is the one
  cylinder of the radius w / (cot(a/2) + cot(b/2)), half the width between parallel sides.
  Proved by the solid: `[a]_z_stop.f3d` (two full rounds beside three other fillets and two
  chamfers) gives exactly its stored solid so.
  **The flat end of a wall between two cylinders of one axis**, square to it, is rounded as a ring
  of half the wall's thickness. Proved by the bodies the file keeps of the steps, in two designs of
  `EnderWire-Open-Initial.f3z`: 10188 of `Mount` (`a49ab831-...`, both ends of a half tube of 4
  and 5.5 mm: the body of step 8 exactly) and 328190 of `Servo Box` (`daf26303-...`, the same
  half tube: +7.206 mm³ and -18.2488 mm² in the file and in SolidCraft).
  Not read, two more in `Carriage` (`440eaf6d-...`): 28535, whose side faces reach past the
  edge's line on both sides (2.5 mm between parallel walls; SolidCraft refuses that radius
  there, "a contact line leaves the face it rolls on"), and 8870, a flat face between a slanted
  plane and a cylinder along the edge (the circle that touches all three has 0.5906 mm;
  asked for so SolidCraft leaves the body as it was).
- **Several sets in one fillet are several radii**, each set with its own holder; the u32
  4 bytes behind the item `Radius` is there the set's number, elsewhere leftovers.
- **Faces picked**: a set has two slots for a holder, the first directly behind the lead
  (edges), the second behind the first, null or not, and 17 zeros (19 in class version 10)
  (faces); 3 zeros, then the item `Radius`. A set has one
  of them or both. The selections of the second have a copy of class `C46D3EEB` ("A face
  picked for a fillet or a chamfer"). Design 41 of `b5492214701c95e8efee`, Fillet2 (set
  417); `pin.f3d` of `Magum23__DTS-diy-wheel-truing-stand`, Fillet1. Two sets have one more
  object in front of the second holder, `90055C05` (5054 of `CUBIC TORCH v11.f3d`) and
  `60403D47` (5957 of `Filter_Challenge Exercise_CAD.f3d`): not read.
- **A rule fillet: `DFE2F969`** (class version 0): a pick that keeps the edges a
  rule gave, not picked ones. From byte 19: `00 00`, a reference to `5E1EC0D0`, u32 1, two
  GUID texts, u32 2, u32 0, u32 count and that many copies of edges (the classes of a
  selection's), u32 1, the body record. The radius is an item behind it, not a set's
  `Radius` in its place:
  - in a set with no parameter where the others have it, the item with the role `Radius` behind
    the holder: 29 bytes that are 0 but the seventh, 1, in version 9 (33 and the ninth in
    version 10), then the holder. 7624 (`d50` 3 mm, item 7635, 49 straight edges) and
    7896 (16 straight, 1 circular) of `side_skirt_a_300_x2.f3d`, 3250 (12 edges), 3304
    (16) and 57612 (4) of `Micro Class Drone`; 9691, 757407, 757744, 757945 and 758202 of
    `EnderWire-Open-Initial.f3z`, 5230 of `Prusawire.2026.R1_Modele`;
  - **without a set** (the header's count is 0, then u32 1, `01 01`, a reference to an item with
    the role `radius`, u32 2, u32 3, u32 1, the holder): 539 of `Reciprocating Motion.f3d`
    (`d10` 2 mm, item 552; 10 straight edges, 2 on splines), 13185 of `3-8 Sample File.f3d`
    (`d62` 5 mm, item 13192; no copy).

  **The rule of a rule fillet, `5E1EC0D0`** (class version 0), from byte 19: `00 00`; u32 count
  and that many references; u32 0; a reference to its kind `84845197`; u32 count and that many
  references. The references are recipes `7ACC2A03` of faces or `90055C05`, which hold the number of
  a feature. The kind (class version 0, 29 bytes) is `00 00` and two u32:
  - `0, 2`, one list, the second: **every edge of these faces**. 551 of `Reciprocating Motion.f3d`
    names five faces, and their edges in the model blob are the 12 edges its pick keeps, point for
    point. 13191 of `3-8 Sample File.f3d` names one, the end of a cylinder of r 12.5 mm (tag "2" of
    400, 429), whose pick keeps no copy: the model blob `bea918cb-...` has it as it was before
    the fillet; the `.smbh` has it with the r 7.5 mm the fillet left.
  - `2, 2`, one list: not every edge of the faces. 26114 of `Prusawire.2026.R1_Modele...`
    names six faces and its pick keeps 6 edges, the sides of one hexagon; 757756 and 758214 of
    `EnderWire-Open-Initial.f3z` name three faces and their picks keep 8 edges each. With features: 7828 of
    `side_skirt_a_300_x2.f3d`, 3260, 3314 and 57622 of `Micro Class Drone.f3d`, 757636 and
    757956 of `EnderWire`. Which edges it gives is not worked out.
  - `2, 0` (7907 of `side_skirt`: a feature in each list) and `0, 0` (9939 of `EnderWire`: a
    feature, then four faces): both lists are filled, so likely the edges between the two.

  Proved by the solid with a set: `Cam Mount` of `Micro Class Drone.f3d` (one extrude, three
  fillets, one chamfer; one of the fillets is a rule fillet) gives exactly its stored solid. Without a
  set 13185 does: r 5 on the top circular edge of `Switch`, the one edge of its rule's face, is the
  stored solid (14342.49 mm³, 3158.27 mm², 4 faces).
- **No set, no size**: 6956 of `door_hinge_x4.f3d` (258 bytes) and 262114, 306403 and 307183 of
  `Halo Controller v137.f3d` (stream 3) name neither an item nor a holder; 63615, the same fillet
  in the six files of PrintNC V4 (stream 8), names a holder of 8 selections and no item, and no
  copy of an edge stands behind it. Nothing in them says a radius.

**The holder `2CA5A1CD`** (class version 1) from byte 19: `00 00`, u32 count, that many
references to selections `5662F619`, `00 00`, u32 1, a reference to `2DF7DA30`, ...

**A selection `5662F619`**, one edge, from byte 19: 3 zero bytes (class version 2) or 4
(version 3); a reference to its recipe `7ACC2A03`; u32 1; s16 GUID (36 characters); s16
GUID; u32 2; u32 (0 or 1); u32 count of copies (1); a reference to the copy; `01 00 00 00`;
in stream 3 a reference to the body record `D26351F0`; ...; a reference to the fillet.
Class version 1 (255 selections in the corpus) is not looked at.
The body record is that of the body the edge was picked on: seen where an edge of another body
lies in the same place, `CleanArm-01.f3d` (Fillet3), `Shifter_Cover v6.f3d` and `v9` (`Plug`,
Fillet1; the other body is of another component) and `entire assembly v5.f3z` (`battery box v4`):
rounded on the body so named, each component is its stored solids.

**The copy is the edge's geometry**, in the component's coordinates, cm, as the edge was
when the fillet was made. A copy has the 19-byte head, `00 00`, the numbers from byte 21,
then `00 00 00 01 00`:

- `50AEE8B4`, 74 bytes: a straight edge, its start point (3 f64) and the vector to its
  end (3 f64).
- `B0B3FA59`, 122 bytes: a circular edge: centre, normal, reference direction (unit, at
  right angles to the normal), radius, start angle, end angle, as a sketch circle (0 to
  2π: the whole circle), e.g. `0 0 1.2 | 0 0 1 | 1 0 0 | 0.15 | 0 | 6.28319`.
- `98E8921B`, 130 bytes: an edge on an ellipse: centre, major direction, minor direction
  (units at right angles; here the second triple is **not** the normal), major radius, minor
  radius, start angle, end angle (13 f64). The point at the angle t is centre + major · cos t ·
  first + minor · sin t · second. All 937 of the corpus' fillets and chamfers have this form;
  proved by the ends: in 8 components 32 of 34 such edges end where another picked edge does
  (read with a normal 4 of 34), e.g. Chamfer1 (1072) of design 101 of
  `EnderWire-Open-Initial.f3z`; 2116 of `handle_a_x2.f3d`.
- `2319971D`: an edge on a spline, behind the head `00 00 00 00`: u32 degree; f64 1e-9;
  three lists, each u32 count, u32 room, u32 8 and its f64s: the knots, the weights (count 0
  when not rational), the control points (3 f64 each); f64 ~1e-12; `01 01`; f64 start and
  f64 end parameter; `00 00 00 01 00`. All 2292 have this form with knots = points +
  degree + 1 (degree 3 in 2107, 2 in 124 of which 28 rational, 5 in 61); e.g. 2114 of
  `handle_a_x2.f3d`. The count of the third list is that of the points, not of its numbers
  (6 points, 18 f64s, beside 10 knots of degree 3 in 2114). The edge is the spline from the
  start to the end parameter, proved by the ends in Fillet2 of `handle_a_x2.f3d`: the
  spline's value at the start parameter of 2114 is an end of the ellipse edge 2116 (2e-16
  cm apart), its value at the end parameter the start of the spline edge 2115 (0 apart). The
  two parameters are the first and the last knot in all 87 spline copies of 13 files looked
  at; a range inside the knots is inferred to be read the same way.
- **A copy longer than its layout** has the numbers of its class in their place, then bytes
  that belong to nothing (leftovers up to the next object): the line of 94 bytes; line 378766
  of `Teaching+Wall+IND (1).f3z` (4963 bytes), circles 29724 of `z_belt_cover_a_x2.f3d` (2581)
  and 1499516 of `BKHM15_BF15_Risers_and_Stepper_Plates.f3d` (69439). The component of the
  first gives its stored solid exactly with the edge read so.

**A selection with several copies, or none.** The count of copies is also 2, 3 or 4, the
references one behind the other: the edge lies in that many pieces, each copy one of them
(selections 1836 of `Connector_piece.f3d`, 3011 of `chain_anchor_igus.f3d`, 6645 of
`umbilical_mount_front.f3d`, 13523 of `front_idler.f3d`). With 0 copies (2390 of `3-8 Sample
File.f3d`) the edge is not stored: a pick that was lost, by the look.

**A face picked for a fillet or a chamfer** is a selection whose copy `C46D3EEB` (190 bytes: a
u32 and two GUIDs as text) holds no geometry, and whose recipe is a `bounded_face_recipe_data`
(in all 104 sets looked at). The recipe's first entry is the tags of the picked face
("The face a selection names"), the others those of its neighbours (inferred; they tell apart
two faces that a split left with the same tags: selections of Chamfer2 of
`bowen_retainer.f3d`, the faces `10` of 312 and 313 with the neighbour (`5`, 320) and (`3`,
320)). The size goes to **all the edges of that face as it was before the feature**. Proved by the
solids: `deck_panel_front_m3_countersunk_screws.f3d` (Chamfer1, one face),
`bowen_retainer.f3d` (Chamfer2, two faces), `[a]_Railstops_x6.f3d` (Chamfer2, two sets of one
face each) and design 40 of `RCM_f360_archive.f3z` (Fillet2) give exactly their stored solids,
with the edges taken in SolidCraft from the body before the feature and also with the
edges of **the copy of the face kept alone in the `.smb`** under the first entry's tags ("The
face a selection names"); design 58 of `Top_Assembly_112926.f3z` (Fillet1) with the former. Of
the copies:

- **Which kept face is a pick's.** The tags alone leave it open where the design keeps
  several faces under them. The number at the head of the pick's copy `C46D3EEB` (the u64 at
  byte 21) stands in the list `E55D0457` of the `.smb` of the pick's component ("A base feature's own
  body", the ids), and the record of the `.smb` at that place, #1 for the first id, is the
  face that was picked, as it was. The blob object `40DCC3F4` names the list, its container
  the component. The number is unique within a component only. Evidence: all 390 picks of fillets and
  chamfers in the 63 files up to 20 MB that have one (each pick with one copy) lead this way to
  a face record that stands alone with its edges; in 389 the face has exactly the tags of
  the recipe's first entry, though no tag was used to find it: 195 where the tags find one
  face too (the same edges in all 73 sets the tags settle), 194 where they find several. In the
  390th (selection 37628 of `z_mount_rear.f3d`, the pick (`1`, [413, −416])) the kept
  face, record 6 of 9 edges, has that tag and more, so the tags alone found none. By the
  solids: `[a]_Railstops_x6.f3d`, where the tags find several, gives exactly its stored solid
  with the edges of the faces so found. The faces an OffsetFaces moves and a Shell opens
  follow the same rule ("OffsetFaces", "Which copy is the picked face").
- A copy can be an earlier state of the face: in `deck_panel_front_m3_countersunk_screws.f3d` it
  lacks the arcs of the corners Fillet2 rounded before; the tangent chain brings them in.
  Not so in `110mm_Y_alignment_spacer_x2.f3d`: a joined Mirror1 (object 1052) stands before
  Chamfer1 (772, two whole faces), and the copies of both faces are the left half's, 32 edges
  with the one on the mirror plane, which the joined solid has not. The chain reaches only a
  part of the right half: 8888.835 mm³ and 84 faces, stored 8875.288 and 89. An edge
  of the copy in the plane of the joined Mirror before it tells such a copy: without that edge and
  with the others mirrored the solid is the stored one. One file known.
- `CD57BC48`, `E03784ED`: not read. In the 41 designs:
  273 straight, 53 circular, 25 `C46D3EEB`, 16 `2319971D`, 6 `98E8921B`, 2 others.

**The recipe `7ACC2A03`** names the edge by the faces that meet in it ("The face a
selection names" has the layout), s8 `edge_recipe_data`. Not read for an edge: the copy
says where the edge is.

#### A profile of faces

An extrude whose profile is faces of a solid has no sketch. Its profile holder
`2CA5A1CD` (the one that is none of its start's and its extents') lists one selection
`5662F619` for each face, read as "The face a selection names" says: recipe, copy, the
body record of the body the face was picked on. Its start is the profile's plane; which
way it runs is "The direction and the side" below.

- **The outline is the picked face's, not the body's.** `arm.f3d`
  (`github/itsebuka__3-DOF-Robotic-Arm/`) Extrude3 (407, join 12 mm, selection 418): the
  kept face #10 has seven holes of radius 3.5 mm, the body's face at that place has
  them of radius 2 (a later edit of the holes); the stored solid has the 3.5. With the
  body's face the solid is 2177.1 mm³ too large, 7 · π · (3.5² − 2²) · 12; with the kept
  face's outline it is exactly the stored one. Of the corpus' differing histories with an
  extrude of a face (40, 32 of them opened so) the kept outline cures no other (`Key Spacer` of
  `DUAL Encoder.f3d` and `SINGLE Encoder.f3d` differs in its bodies either way).
- `Tweezers.f3d` (`github/JonathanCastilla__P4HBionics-Introduction-To-Parametric-Design-In-Fusion360/Exercises/Exercise1_Tweezers/`,
  76 KB, nothing else unread): extrude 832 (join, a distance), holder 972 → selection
  975 → recipe with the first entry (`4`, 301), body record made by the extrude before
  it. The `.smb` has under that tag a body of one face, the plane through (−35 −5.5 0) mm
  with the normal (−0.087156 0.996195 0), which is the extrude's direction, and the same
  plane twice more as a face of 12-face bodies. Extrude 889 the same with (`10`, 301)
  and the direction (−0.087156 −0.996195 0).
- `3D model Exercise.f3d` (`github/paulsamuel-w-e__Fusion-360-Projects/`): extrude 2611;
  the body of one face has the plane at y = 83.6 mm, the 5-face body of the final state
  has the face under the same tags at y = 83.1 mm (a MoveFace came after). **The body of
  one face is the face as it was when it was picked**; the faces of larger bodies under
  the same tags are later states.
- The tags do not name one face of the design: `ElbowBracket.f3d` (same repository as
  Tweezers, `Exercises/Exercise2_ElbowBracket/`) extrude 659 has two selections 670 and
  674, both with the first entry (`2`, 304) and the same body record 511; the `.smb` has
  two bodies of one face under that tag, the planes through (2 9.33975 7.5) and (2 22
  7.5) mm (the two circles one extrude made). Which selection is which is told by the
  root faces (next), not by the first entry.

**The roots: which kept face is a selection's.** The blob's list `E55D0457` ("The blob
object `40DCC3F4` refers to an object `E55D0457`" above: n ids, falling) names the first
n records of the `.smb` behind its header, the roots, one id for each in the stream's
order; the listed bodies follow them. **An id is the counter of a copy `C46D3EEB` of
the blob's component (the copy's u64 at offset 21, "The face a selection names"), and
the record at the id's place is what that copy keeps**: a `face`, an `edge` or a
`body`. A counter is one component's: the same number is another copy in another
component. So the face of a selection is read, not searched: its copy, the copy's
counter, the place of that number among the ids of its component's blob, the record at
that place. A root face is the face of a one-face body further down the stream in
most, a face of a whole body in some (`Shifter_Cover_single.f3d`,
`github/doudar__SmartSpin2k/Hardware/Common Assets/Shifters/CAD/`, component 1842: root
face #3 with the tag (`3`, 453) is a face of the 190-face body #1201; `#n` is the n-th
record of the stream, the header being 0).

- `btt-hdmi-5-prusawire-mount.f3d` (`github/Positron3D__Prusawire/Mods/BTT HDMI 5
  Mount/`, stream 8, blob object 24, `…0085e89a03f1.smb`, list 25): 66 ids, 66 roots (12
  faces, 20 bodies, 34 edges). Ids 2397 down to 2393 are the roots #1 to #5, faces, and
  the counters of the copies of the selections 11373, 11369, 11365, 11361, 11357; 2388
  is #6, a body, the copy 11195 of the `0897AF07` 10075; 2386 is #7, a face, the copy
  11182 of selection 10065; 2385 to 2383 bodies (copies of `0897AF07` 2997 twice and of
  the sketch selection `4BD53E5A` 8861); 2381 to 2366 the edges #12 to #27 (copies of 16
  `50AEE8B4`); 2365 the face #28 (selection 2839); and so to the end: the faces #42,
  #43, #53, #62, #63 are 2350 (selection 1119), 2348 (3793), 2338 (426), 2328 (567),
  2326 (4328). 61 of the 66 ids are a copy's counter (12 of `5662F619`, 31 of
  `50AEE8B4`, 3 of `B0B3FA59`, 10 of `0897AF07`, 5 of `4BD53E5A`); the bodies of the ids
  2382, 2360, 2344, 2333 (each one below a `4BD53E5A` copy's) and 2257 have none.
  Selection 10065 is the profile of Extrude7 (object 10054, cut `-6.00 mm`, holder
  10062, recipe 10068 with the first entry (`2`, 301), body record 398); four bodies of
  one face carry (`2`, 301), of 39, 39, 208 and 1080.05 mm², and the list gives the one
  of 208 mm² at z = 15 mm.
- `corner_ptfe_plate.f3d` (`github/VoronDesign__Voron-Trident/experimental/horiz_chain_umb/`,
  component 3, `…ed1137d9.smb`, 98 roots): the root faces #2, #8, #9, #31 are the
  counters 1411 (selection 8447, the profile of Extrude18), 1405 (5125, the plane of
  Sketch7), 1403 (7289, OffsetFaces1), 1381 (7954, DeleteFace2); #32 to #49 the 18
  copies 1380 down to 1363 of the six fillet sets `A9D2884D` 4218, 4232, 4246, 4642,
  5482, 5496 of fillet 4213, three copies each; #52, #63, #72, #81, #88, #95 the
  counters 1360, 1349, 1232, 1163, 1155, 1148; the 21 edges #10 to #30 the counters 1402
  down to 1382.
- A selection with several copies names several faces, one copy each:
  `single chanel pipette holder (spring).f3d` (`github/liangy10__APP2/`), selection 5777
  of `face_recipe_data` with the first entry (`2`, 301), (`24`, 347), (`26`, 347), (`4`,
  350) has the copies of the counters 4348, 4347, 4346, and their root faces #60, #61,
  #62 carry (`2`, 301), (`24`, 347); (`4`, 350); (`2`, 301), (`26`, 347); selection 6796
  the same with 4329 to 4327 and #79 to #81. `corner_panel_clip_3mm_x12.f3d`
  (`github/matthewlloyd__Voron-Parametric/Voron-2/VORON2.4/Panel_Mounting/`): selections
  1992 and 2034, two copies each.
- **Counted** on the 65 `.f3d` files up to 20 MB that hold an extrude of faces the
  importer refuses (39 below 3 MB, 26 above), 582 blobs with a list: the ids fall in
  every list, no blob has fewer leading records than ids, and each of the 4182 root
  faces has an id that is the counter of a copy of its component's, held by a
  `5662F619` (4124; whatever uses the selection: an extrude's profile, a sketch's plane,
  a work plane, a chamfer, OffsetFaces, DeleteFace) or a fillet set `A9D2884D` (58).
  The tags of the selection's first entry against the root face's: the same in 3933;
  one a part of the other in 149 (a face made of several, or cut since); the same
  texts with other ids in 25; some in common in 9; texts in common in 8; none shares
  nothing. Of the 4183 copies of selections whose recipe is not an `edge_recipe_data`,
  `vertex_recipe_data` or `body_recipe_data`, and of `A9D2884D`, every counter is in
  its component's list and 4182 stand at a face. The one that does not:
  `midspan_panel_clip_3mm_x12.f3d` (beside the corner clip), component 203 (blob
  object 373, `…fc38acd0.smb`: ids 3, 1, 0, then its 3 bodies): id 3 is the counter of
  copy 1755 of selection 1733 of an Align `359F7902` (object 1716; recipe 1736 of the
  second layout with the first entry (`27`, −300), body record 430), and root #1 is an
  `edge`. So the kind of record at the place says what a selection keeps, not its
  recipe. That copy is a form of 200 bytes that ends with a reference to the `4B31DA1B`
  1753 (not read). 14 copies of `5662F619` in all stand at an edge. Bodies and edges
  were compared in `btt-hdmi-5-prusawire-mount.f3d` only (the classes of their copies'
  holders are not led to a component by the study reader).
- **The first entry's tags are not always the kept face's**, so a search by tags misses
  faces the list gives: `Duct_Printed_Mount_Adapter.f3d`
  (`github/railcore__parts/STL/cooling_shroud_hangtight_james_tongue/`, stream 3),
  Extrude1 (object 203), selection 214: first entry (`3`, [300, −336]), (`4`, [316,
  −336]), (`6`, [314, −336]), root face #18 with (`3`, [7260, −336]), (`4`, [7262,
  −336]), (`6`, [7261, −336]), a plane of 513.1772 mm² through (16.7978 −20 −30) mm.
  `TinyEngineerLcdCabinet.f3d` (`github/jamro__tiny-engineer/mods/lcd_cabinet/3d_models/cad/`)
  component 5333764, selection 5333835: (`1`, 2837), (`5`, 2833) against root face #32
  with (`1`, 2837), (`10`, 2833). `TinyEngineerHalloween.f3d` (`…/mods/halloween/…`)
  selection 4241: (`25`, 319), (`3`, 317), (`4`, 319) against root face #46 with (`3`,
  317), (`4`, 319), (`9`, 368). `DUAL Encoder.f3d`
  (`github/daedalas1981__ProMicro-16-Keypad-Breakout/Fusion360/`) selection 22044
  (Extrude33, counter 5174): (`6`, 397) against root face #82 with (`10`, 395), (`4`,
  334), (`6`, 397), a face of 1722.64 mm², while the one face that carries (`6`, 397)
  alone is a face of 418 mm² of a 6-face body.
- **A root face that shares only texts with its selection's tags can lie elsewhere than
  the body it was picked on is built.** `Duct_Printed_Mount_Adapter.f3d` Extrude1 (new
  body `5 mm`, direction (1.4e-16, 1.2e-16, −1), the first feature behind a Base
  Feature `D7015B81`): root face #18 is a plane at y = −20 mm with the outward normal
  −y, across the extrude's direction, while the body the extrude makes lies between z =
  418.85 and 423.85 mm (its Chamfer1 has an edge through (241.1286, −252.9414, 418.85)).
  `case bottom - F3Z.f3z` component `case bottom v6`, Extrude9 (new body): the root
  face lies at z = 127.825 mm, outward +z, a strip through (1.5258, 0.7339, 127.825),
  while every sketch and face of the features before it lies at z ≤ 0. Written from
  those faces SolidCraft finds no face at the point (`has no closed profiles`) in both.
  So a root face is the picked face in place only where it shares a whole tag, text
  and ids, with the selection's (the 25 and 8 of the count above are not).
  Inferred, not shown: the face is kept as its body was before a transform (the
  direction's rounding in the first is a product's).
- **The stored solids bear it out.** The test: an extrude of one side by a distance
  from the profile's plane; its face moved by that distance along its normal ("The
  direction and the side"); a planar face of the `.smb` in that plane with the same
  area and the same box is the extrude's end face. Where other one-face bodies of another
  outline carry the selection's tags, the root face the list gives has an end face and
  none of the others has one, in 20 extrudes of 7 files: `btt-hdmi-5-prusawire-mount.f3d`
  Extrude7 (root face #7 of 208 mm², end face #5; #3, #4 of 39 mm² and #28 of 1080.05
  mm²: none); `prop_v2.f3d` (`github/jyjblrd__single-propeller-drone/`) Extrude39
  (object 44315, selections 77331 and 77335: root faces #61 and #62 of 2.5157 mm², end
  faces #3201 and #3195; #71 of 103.7412 mm²: none) and Extrude40 (44388);
  `VZ330-AluZ-BedWago.f3d` (`github/VzBoT3D__VzBoT-UserMods/CapnKrunchy/Aluminum_Z_WAGO_Mount/CAD/`)
  Extrude4 (937: #45 and #44 of 9.5116 mm², end faces #901 and #895; #88 of 1773.5751
  mm²: none); `Handregler_v132.f3d` (`upload-1a251d540ef94d6e/`) Extrusion4 (586490: #3
  of 578.656 mm², end face #1037; #2, #4, #5: none); `wheel_mesh.f3d`
  (`github/jcristancho2002__Hybrid-Air-land-Robot/`) Extrude11 (31522, four selections)
  and `Arms_Body v1.f3d` beside it, 12 extrudes (Extrude48, object 53068, first entry
  (`1`, 326): root face #879 of 243.4443 mm², end face #79945; #2192, #2193, #2194 under
  the same tag: none); `ba_drive_units.f3d`
  (`github/VoronDesign__Voron-Trident/CAD/native_assemblies/`) Extrude4 (192444) and
  Extrude5 (192514). In 69 more the root face and another face both have one (the ten
  `Case_Revision 1 v*.f3d` of `github/doudar__SmartSpin2k/Hardware/V1 - Archive/Case
  Version1/F3D Files/`, six extrudes each, and 9 of `Arms_Body v1.f3d`), in 2 neither:
  they decide nothing. No extrude has a root face without an end face while a face that
  is no other selection's has one: `Arms_Body v1.f3d` Extrude19, 20, 21 (objects 9559,
  9602, 9657) share the first entry (`1`, 326), the list gives them #2194, #2192, #2193,
  and only #2194 has an end face (#40968), so the two others decide nothing.
- Looked at and ruled out as what ties a selection to its kept face: attributes on the
  kept body, its lump, shell and face (the tag attribute only; `sketch_attrib_def` on
  edges); the order of the selections' object ids; the order of the timeline; the copy's
  other bytes, which are of one form for every class that uses it.

**Several faces.** Each selection has a recipe and a copy of its own; selections of one
extrude may have the same first entry (two faces one feature made) or different ones.
Each is its own root face. In every extrude of the corpus whose faces were all found
the faces lie in one plane and face one way (inferred to hold always: a profile of
faces in several planes was not seen).

- `SINGLE Encoder.f3d` and `DUAL Encoder.f3d`, component `Key Spacer`, Extrude9: a cut
  of two faces at z = 7 mm. Built by hand in SolidCraft with the two faces found at a
  point inside each copy, the body has 7252.054141 mm³, the stored one 7252.054216.
- `Iteration 1.f3z`, component `1st stage planet carrier`: built so, the component
  equals its stored solids.
- **A face kept twice.** `Final gear box for robotic arm base.f3z`, component `Planet
  Carrier`, Extrude4: two selections with the first entry (`2`, 464), four bodies of one
  face under it, two and two the same face (the same plane, every edge the same within
  1e-5 mm). Extrude5 there has three selections, faces at z = 21 mm. What the root faces
  say of it: every copy of every selection that keeps a face has its own root face, so a
  face is kept once for each feature that picked it and once for each copy of a
  selection of several. This file was not read again for it.
- More one-face bodies under the tags than selections, different faces (22 components of
  16 files; `Iteration 1.f3z` component `shoulder`): the root faces tell the picked ones
  apart (above).
- A ring sector (two concentric arcs and two lines) is a common outline of such faces:
  `robotic arm shoulder_BASE.f3d`.

Counted over the whole corpus (693 files read), an extrude with several face selections
holds back a component in 52 files, and alone in 9 components of 7 files.

**The direction and the side.** **An extrude of faces by a distance runs along the
faces' outward normal for a positive distance and against it, into the body, for a
negative one. The header's direction does not tell the side.** Proved on the stored
solids by the end face (the test above, the root face moved by the distance along its
outward normal and against it), over the extrudes of the 65 files that have faces alone
as their profile, one side, a distance and the profile's plane as their start: 380 have
an end face on one side only, and it is the side the rule gives in all (join, positive:
206 outward; cut, negative: 160 inward; join, negative: 8 inward; cut, positive: 2
outward; new body: 2 and 2). 14 have one on both sides and 21 none (a later feature
took it away, or a cut ran out of the body): they decide nothing.

- The header's direction is the outward normal in 367 of the 380, **its opposite in 5
  and along neither in 8** (at right angles in all 8), and the side is the distance's in
  each:
  - opposite: `dual channel pipette holder (spring).f3d` (`github/liangy10__APP2/`),
    component 844, Extrude19 (object 4275, join `0.35 mm`, direction (6.0e-15, −1,
    1.4e-17)): selection 4286, root face #24 of 78 mm² at y = 2.34987 mm, outward +y; its
    end face at y = 2.69987 mm is root face #18, the profile (selection 7086) of
    Extrude21 (7075, join `0.4 mm`, the same direction), whose end face #1316 lies at y =
    3.09987 mm. `single chanel pipette holder (spring).f3d` component 1580, Extrude19
    (20585, join `0.35 mm`, direction (0, −1, 0)): selection 20596, root face #2 of 78
    mm², outward +y, end face #866. `DUAL Encoder.f3d`
    (`github/daedalas1981__ProMicro-16-Keypad-Breakout/Fusion360/`) Extrude33 (22033,
    join `2.50 mm`, direction (−1, 0, 0) to the last bit): root face #82 at x = 75.6 mm,
    outward +x, end face #10021 at x = 78.1 mm. `end effector.f3d`
    (`github/itsebuka__3-DOF-Robotic-Arm/`) Extrude7 (203692, cut `-5 mm`, direction (0,
    0, −1)): root face #4 at z = 30 mm, outward +z, end face #1294 5 mm inside.
  - along neither: `arm.f3d` (same repository) Extrude3 (407, join `12 mm`, direction
    (−1, 1.8e-26, 8.2e-15)): selection 418, root face #10 at z = 42 mm, outward −z, end
    face #746 at z = 30 mm. `ERCF Reprack Mount.f3d`
    (`github/EtteGit__EnragedRabbitProject/usermods/Reprack_CP_Spool_Mount/`) component
    159, Extrude2, 4, 8, 9 (479, 650, 1216, 1419; cuts): e.g. 479, `-25.00 mm`, direction
    (0, 0, 1), root face #76, outward +x, end face #70 25 mm inside. `sturdy_handles
    8.5mm.f3d` (`github/Jaans__Voron-Printer-Mods/Sturdy-Handles/CAD/`) Extrude25 (13296,
    join `15.5 mm`, direction +y, outward +z, end face #6609). `dual chanel middle bit
    (spring).f3d` Extrude7 (2361, join `1 mm`, direction −y, outward +z, end face
    #1831). `end effector.f3d` Extrude9 (207752, join `3 mm`, direction +z, outward −x,
    end face #992).
- So the solid runs along the face's normal whatever the header's direction. What the
  direction is there (inferred): the normal as the design saw the face when the extrude
  was written, as for a sketch ("The matrix a sketch holds"); many of these vectors
  carry the rounding of a product (6.0e-15), `DUAL Encoder.f3d`'s does not. In the dual
  pipette holder the component 844 has an `84E6245F` (object 1116) with the rows (−1, 0,
  0, 6.49701) (0, −1, 0, 1.4) (0, 0, 1, 0), a half turn about z that takes +y to −y;
  `DUAL Encoder.f3d`'s extrude is in the root component. **No object of the profile
  holds a matrix**: no 16 f64 that are a rigid matrix other than the identity in the
  extrude, its holders, selections, recipes, copies and body records, looked for in the
  49 extrudes of the 65 files that are not of the plain form or not along the normal;
  `arm.f3d` has none anywhere that turns −z into −x (its only ones: the `F47A46FB` 562
  and 598, a turn about z).
- Not shown: an extent through all (one extrude of faces in the corpus), where only
  the header's byte P could tell the side.
- **A start at an object or at an offset, an extent to an object and a second side are
  a sketch profile's** ("The extrude", the same header fields and parameters), counted
  along the faces' outward normal where a sketch's are counted along its normal. Shown
  for the extent to an object: `corner_panel_clip_3mm_x12.f3d`
  (`github/matthewlloyd__Voron-Parametric/Voron-2/VORON2.4/Panel_Mounting/`) Extrude4
  (object 1061, join, extent 2 to the holder 1080, `Side1Offset` `0.00 mm`, byte P 1,
  direction (0, 1, 0)): its profile is a face at y = 3.2 mm, outward +y, and the face it
  goes to lies 4.4 mm against that normal; the body after it, built so, has 2614.8357
  mm³, the volume of the body the file keeps of that step, and 2380.1149 mm³ after the
  Chamfer3 behind it, the file's again (`autodesk2sc --history-steps`). Borne out by
  the build, the history with such an extrude giving exactly the component's stored
  solids in SolidCraft: one face to an object in `Two Button.f3d` (`Case`), `macro
  keyboard v2.f3z` (`horizontall knob`, two such extrudes, and `push button swich`),
  `the-circuit-graver-ii v42.f3z` (`gantry`) and `New assembly.f3z` (`New x carriage`,
  two); several faces to an object in `TinyEngineerLcdCabinet.f3d` (`CabinetBody`). The
  other three by inference only: no component with one is confirmed by its stored
  solids yet (each has another feature that is not read or that SolidCraft does not
  build). Counted over
  the 61 of 65 files with a refused face profile that read within 15 minutes, by
  components: one face to an object 95 (35 files), several faces to an object 13 (11),
  several faces from an object 7 (7), one face from an object 2 (1), one face at an
  offset 2 (2), several faces at an offset 1, one face symmetric 2 (1; the distance each
  side's), one face to two objects on two sides 1.
- **Faces and sketch curves in one profile run as the sketch's regions do**: along the
  sketch's normal by the distance's sign, whatever the faces' outward normal is. The
  faces lie in the sketch's plane. `Cable Chain Guide for Centre Gantry v9.f3d` extrude
  523 (join `-7 mm`, direction (0, 0, −1), the face's outward normal; profile holder
  with the face selection and the pieces 1857 of sketch 239, whose placement is the
  identity: normal +z): the end face #391 lies 7 mm outward, at −z. `TinyEngineer.f3d`
  (`github/jamro__tiny-engineer/3d_models/cad/`) component `Mug`, Extrude2 (3685392,
  join `2.5 mm`, sketch `Sketch1` in z = 0 with the normal +z, the face's outward normal
  −z): end face inward, at +z. `TinyEngineerHalloween.f3d` component `LampBase`,
  Extrude11 (5106824, join, positive, sketch `Sketch5` in z = 26 mm with the normal +z,
  the face outward +z): outward. The last two are borne out by the build: the faces
  extruded as the sketch's regions give exactly the stored solids of `Mug` and
  `LampBase` in SolidCraft, and of `SkeletonSideBearingSup` in `MOD_JOINT.f3z`. Counted: 10 components in 9 files have such an extrude.

**Counts**: the 524 extrudes with such a holder in the 557 `.f3d` files of the corpus up
to 20 MB (92 files have one). By the Python study reader, whose surface and loop reading
fails on some blobs ("not read" below):

| | extrudes |
|---|---:|
| one face selection | 465 |
| two | 30 |
| three to fifteen | 29 |
| operation join / cut / new body | 314 / 197 / 13 |
| start: the profile's plane / an offset / an object | 517 / 3 / 4 |
| extent: a distance / to an object / all | 495 / 28 / 1 |
| two sides | 4 |
| the holder lists a sketch selection `4BD53E5A` beside the face | few (`Cable Chain Guide for Centre Gantry v9.f3d` extrude 523) |

and their 675 face selections:

| | selections |
|---|---:|
| body record made by an extrude of the same component, earlier in the list | 492 |
| by another feature of the same component, earlier (`D7015B81` 44, `65CA3206` 36, `62B85DC3` 19, `F193B033` 10, others 14) | 123 |
| by an extrude of another component, earlier | 21 |
| no body record, or its maker not found | 39 |
| one body of one face under the tags, a plane | 235 (14 of them: the header's direction is not along its normal) |
| several bodies of one face under the tags, planes (in several planes: 79) | 120 |
| a body of one face, a cone | 1 |
| the tags only on faces of larger bodies: planes | 82 |
| the tags only on faces of larger bodies: surface not read, or cones | 233 |
| no face under the tags | 4 |

A face that is not planar is rare where the surface reads (cones: 4 selections). The
outline of the 235 kept planar faces: one loop in most, two in 45; edges straight
only 125, circles or ellipses only 183, both 301 (counted over every body of one face).

**The edges of the kept face.** The body of one face is a sheet: a `face` record with
its loops, coedges, edges and vertices as in a solid, no other face on its edges.
**Its outline is stored whole**: each loop's coedges in their `next` order, each edge
with its two parameters and its sense (docs/inventor/FORMAT.md section 6: a reversed
edge runs from curve(−t0) to curve(−t1), a reversed coedge walks it backwards), and each
`intcurve-curve` with its control points (there, "Spline curves"). So which of the two arcs
between an edge's ends it is, and where a spline edge runs, are in the bytes; the
shared reader gives an edge as its curve and its two end points only. Walked so, with
every edge sampled between its parameters, each loop closes and the edges end at their
vertices:

- A face with spline edges. `cover-arrow-vertical v4.f3d`
  (`github/Jaans__Voron-Printer-Mods/Bouncy-Mouse/CAD/`, stream 5,
  `…af2742afd.smb`), Extrude 207 (cut `-0.2 mm`): holder 215, selection 218, recipe 221
  with the first entry (`16`, −300), body record 206; kept face #3 (body #32), a plane at
  z = 0.8 mm, one loop of 16 coedges, 9 lines and 7 `intcurve-curve` (edges #81, #229,
  #661 by `ref` 1, 4, 13; #667, #353, #148, #50 as `exact_int_cur` 22800 `nubs` of
  degree 3 with the knots 0 and 1, 4 control points, parameters 0 to 1). Sampled: 48.638007
  mm², the edges' ends 5.3e-13 mm off their vertices, no gap between one edge and the
  next; the face #2290 of the 114-face body #5 has the same outline. Extrude 334 there
  (join `0.4 mm`): selection 345, kept face #4 (body #37), 2 loops, 16 lines and 8 arcs,
  18.727086 mm².
- Several such faces. `cover-preheat v2.f3d` (same folder, stream 5), Extrude 210 (cut
  `-0.2 mm`): selections 221, 225, 229, 233, 237, 241 with the first entries (`47`),
  (`70`), (`118`), (`108`), (`81`), (`21`), all −300; kept faces #14, #13, #12, #11,
  #10, #9 (bodies #117, #113, #109, #105, #101, #97) in z = 0.8 mm of 11.399589,
  12.393514, 1.215896, 11.359696, 1.211725, 11.434654 mm², 4 to 19 spline edges each,
  the ends at most 8.5e-14 mm off their vertices. Extrude 949 (join `0.4 mm`):
  selection 960, kept face #2 (body #87), 18.727086 mm².
- A face inside the whole circles of its own arcs. `7.000 HS Shaft.f3d`
  (`github/VEX-CAD__VEX-CAD-Fusion-360-Library/Motion/HS Shafts/`, stream 8), Extrude
  610 (join `3.50 in`): selection 621, recipe 624 with the first entry (`1`, 305), kept
  face #4 (body #36) at x = 177.8 mm, one loop of 4 lines and 12 arcs: four of radius
  3.81 mm about the face's middle and eight of radius 0.127 mm at the corners; 38.341840
  mm². Every point of the face lies inside the circles of the four large arcs. Extrude
  744 (cut): selection 755, first entry (`2`, 308), kept face #2 (body #31) at x = 266.7
  mm.
- Edges off the plane. The sampled points of a kept planar face's edges lie off the
  face's own plane by more than a nanometre in some files, largest distance for each
  such face, mm: `Robotito v3.f3z` component `Body1` 1.16e-4; `Arms_Body v1.f3d` 1.5e-4
  (two faces), 1.3e-3, 1.85e-2; `ESP32 Time Server enclosure.f3z` 7.2e-5 (two); `Left
  Finger BioMech Prosthesis V2 beta.f3d` 1.25e-6 (two), 1.98e-5, 1.28e-4, 2.76e-4,
  3.8e-3. Two groups: below a micrometre (ten faces) and from 1.3e-3 mm up (three). No
  component with such a face is confirmed by its stored solids (each has features that
  are not read). The 1.85e-2 mm of `Arms_Body v1.f3d` is the profile of Extrude38 (50245): one
  straight edge from [45.5760, 13.2298, 9.5240] to [50.4754, 13.6878, 14.2584] mm, whose
  second end lies off the plane, the first on it. The stored face is inexact itself, so it
  stays refused; Split2 (97881, by a face that is not planar) holds the component as well.
- **Loops that touch at a vertex.** `case bottom - F3Z.f3z` component `case bottom v6`
  (`case bottom v4` of `Final Assembly - Gethin75.f3z`, `github/gethin101__Gethin-75/CAD/`),
  Extrude3 (new body, 4 mm): the kept face is the frame an extrude of four strips left, 14
  edges, 5237.671 mm². The left strip ends at y = 146.118614901 and the top one begins at
  146.098076235 (its sketch's mm), so a void of 4.9988 by 0.0205 mm stands between them
  whose opposite corners are a vertex of the outer loop and one of the inner loop: at each
  of the two vertices four of the face's edges end. The body the file keeps of that step
  is exactly the drawn face times 4 mm (20950.684 mm³). In the same
  history **a join whose piece does not touch its body leaves the piece as a body of its
  own**: Extrude36 (two regions) adds one piece of 70.686 mm³ to the body (87732.644 →
  87803.329) and the file keeps the other beside it, until Extrude37 joins both (87874.052);
  and the cuts Extrude38 and 39 leave closed cavities of 90.79 mm³ in the stored solid
  (`autodesk2sc --history-steps`, steps 50 to 56).
- A long narrow face. `plate - F3D.f3d` (`plate v3`): the profile is a face of 379.16
  by 1.5 mm, the side of a plate; the best point of a grid of 40 by 40 lies 0.733875 mm
  from the outline, less than two thousandths of the face's size. With that point
  SolidCraft takes the face and the component builds exactly its stored solids; so
  does `gethin PLATE 2 v4` of `Final Assembly - Gethin75.f3z`, refused for the same.

**Open.**

- The root bodies whose id is no copy's counter (`btt-hdmi-5-prusawire-mount.f3d`: ids
  2382, 2360, 2344, 2333, 2257), and the list's first n u64: what they are. Root bodies
  and root edges against their copies in more files than that one.
- The copy of 200 bytes that ends with a reference to a `4B31DA1B` (the Align's, which
  keeps an edge): one sample.
- A profile selection with several copies: whether all its faces are the profile (none
  was looked at as an extrude's profile).
- The 41 `.f3z` files and the 11 `.f3d` above 20 MB that hold a refused extrude of faces
  were not run against the list or the side.
- Why the header's direction is against the face's normal or across it, and where a
  matrix for it is, if anywhere.
- The side of an extent through all. A start at an object or an offset and a second
  side of a profile of faces against a stored solid.

#### The face a selection names

A selection `5662F619` of a face (class version 2) holds a reference to its recipe
`7ACC2A03`, two GUID texts, a reference to its copy `C46D3EEB` and one to the body record
`D26351F0` of the body the face was picked on.

**The copy `C46D3EEB`** (190 bytes) holds no geometry: after the head and `00 00` a u64 that counts
up through the design's copies, the same two GUID texts, u32 2, u32 0. The number leads to
the kept face ("A face picked for a fillet or a chamfer").

**The recipe `7ACC2A03`**, behind the 19-byte head (empty name): `00 00`, u32 1, u32 3,
u32 count of entries; an entry is a u32 count of tags; a tag is a u32 length and that
many characters (digits: `4`, `14`), u32 0, u32 count of ids, the ids (i32), u32 0.
After the entries a u32 count of a second list (0 in most), an s8 name, then numbers of
the topology (not read). An item of the second list is laid out as an entry, its tags
with an empty text: `7.000 HS Shaft.f3d` recipe 624 has behind its entries
`01000000 | 01000000 | 00000000 00000000 01000000 2d010000 00000000`: one item of one
tag, no text, the id 301; `single chanel pipette holder (spring).f3d` recipe 19549 has
two items, of 5 and of 7 ids. The ids are those of the entries' tags by the look; what
the list says is not known. 74 of the 675 face selections of profiles counted below have
one (59 one item, 15 two); their first entry finds the kept face as the others' does.
Two forms of a profile's face are not read by their tags (`face not read`):
- `FlangeCutter.f3z` (sheet metal) recipes 2041, 2309 and 540057: the u32 behind a tag's ids is
  not 0 but `0x04000022`, `0x04000042`, `0x04000102`, `0x04000200`, `0x04000222` or `0x04000242`.
  Read over it, the rest is laid out as ever, but the faces so named have no copy alone or
  none at all; what the marks say is not known. The number of the selection's copy finds these
  faces: `Y-AxisDragChainShelf` (extrudes 539366 and 539699) then gives exactly its stored solid. The faces of bends and of what an Unfold laid flat
  carry them in the tag attribute of the model blob too (144 of the 194 tagged faces of the blob of
  `sheet metal v1.f3d`). In a recipe whose first entry has none, marks in the entries behind it
  (its neighbours) do not change which face it is: recipe 716 there, tag `2` [303] first, has
  `0x04000200`, `0x04001002`, `0x04002020`, `0x04002040` and `0x04000222` behind it.
- `HapCompass.f3z` Extrude3 (700, selection 260): recipe 263 is a `face_recipe_data` of one entry with
  a negative id (tag `74`, −300). The kept face with that tag is the ring from radius 6 to
  11.3665, and it is **not** what the extrude cut: the step removes 112.33 mm³, which are the four rings
  of radii 1.1 to 2 of its sketch profiles alone (35.06 mm², 3.204 mm deep); with the kept face
  786 go.
The names:
`bounded_face_recipe_data` (a face), `edge_recipe_data`, `vertex_recipe_data`,
`face_recipe_data`, `body_recipe_data` (one tag, no ids: `('305', [])`). **The first
entry of a face's recipe is the picked face's tags**; the entries after it are other
faces (those around it by the look: `Design 22 v1.f3d` recipe 1348: `4` first, then `1`,
`5`, `3`, `2`, all with the id 301). They are one for each edge of the picked face in
most, not in all: of 1097 faces picked for an OffsetFaces or a Shell whose kept copy
stands alone, 806 have as many edges as the recipe has entries behind the first, 205
fewer, 86 more. So their number does not settle which of several copies was picked: of
142 such picks it fits the picked copy alone in 16, others too in 66, the picked one not
in 60 (`Handregler_v132.f3d`, 434903: 7 entries, 5 edges, and another copy has 7). The
rows "recipe of another layout" of the counts below (98 to, 23 from, 848 profile) were
counted before the second list was read: they are the recipes that have one.

**The tags are on the faces of the stored solids.** A face record of a blob carries
`ATTRIB_CUSTOM-attrib` records whose text is `generic_tag_attrib_def`: after the five
fields of an attribute's head that text, three integers (3 3 −1), the text again with a
blank, a count, then for each tag (a length, the text, an integer, a count of ids, the
ids, 0). A face can carry several tags; a face that a later feature split is stored as
several faces with the same tags, in one surface.

**Where the face is.** A component's `.smb` holds, beside its bodies, bodies that keep
the faces that were picked (often a body of one face), with the tags they had; the
`.smbh` body has the face under the same tags when it is still there. So: the faces of
the design's `.smb` blobs whose tags are exactly those of the recipe's first entry (the
same tags, no other) are the picked face, each time it was kept. Evidence:

- `Design 22 v1.f3d`: the start faces of extrudes 1334, 1392 and 1442 have the tags
  (`4`, 301), (`6`, 301), (`2`, 301); the `.smb` has under them the planes through
  (0 −5 0) with normal (0 −1 0), (−10 5 0) with (0 1 0) and (−5 0 −1.5) with (0 0 1) cm,
  each twice; the `.smbh` has the first two. The extrudes built from those planes give
  the stored solids exactly ("Extrude").
- `out/fusion-extracted/cf946d50375d1a5db81a/7.f3d`: the picked face is gone from the
  final body and kept in the `.smb`. The `.smbh` body alone is not enough.
- `python3 -I tools/fusion_history.py FILE --faces` lists it for every extrude.

**Counts**, over 2412 design files (members of `.f3z` counted), a row for each use of an
extrude, by what the tags find in the `.smb` (a surface is found for every face):

| | to | from | second side to | profile |
|---|---|---|---|---|
| one plane, parallel to the sketch | 1119 | 669 | 27 | 2083 |
| one plane, not parallel | 121 | 46 | 2 | 717 |
| several planes | 24 | 15 | | 98 |
| a cone or cylinder | 71 | 1 | 4 | |
| a sphere, torus, spline | 40 | 10 | 4 | |
| surfaces of several kinds | 6 | | | |
| no face with the tags stored | 35 | 44 | | 17 |
| not looked for, a blob over 25 MB | 3 | | | 309 |
| a vertex's recipe ("The point a selection names") | 48 | 3 | | 3 |
| an edge's recipe | 1 | | | 1 |
| a selection of class `5A1BF548` (a plane or a sketch's point) | 118 | 71 | 5 | 541 |
| a selection of a body `9716F783` | 336 | | 51 | 12556 |
| no body record | 30 | | 1 | 64 |

The counts are by the tags alone.

**The number says the face, not the tags.** Over the extrudes from or to a face in the
files up to 20 MB the copy's number leads to a kept plane parallel to the sketch in 871; an
end of the extrude at that plane (with its offset) is a stored plane in 864, 37 of them where
the kept face does not have exactly the recipe's tags and 3 where the recipe is not read
(`Motor design v3.f3d` 2110, 2806, 3992). In 20 the kept face shares no tag with the
recipe: the texts are the same, the ids others (`macro keyboard v2.f3z` 51756: recipe
(`2`, 310 negative), kept (`2`, 452 negative)); there the tags find nothing or, worse,
another face. The 7 left are cuts and joins whose end leaves no plane or lies inside a body
(`Annelise.f3z` 51226: starts at −5.205 between its ends −7.355 and 5.9); `MOD_JOINT.f3z`
81083 and 158729 are not explained. Of the 1101 faces so found for a
start or an end, whatever they are, 1006 are planes, 58 cylinders, 26 splines, 9 spheres
and 2 tori. A vertex's recipe (7) leads to no kept face but to a vertex (below), a body (9) has
no number.

**Open**: what a recipe's second list says; the topology numbers
after a recipe's name; why 79 picked faces of "to" and "from" are in no blob (the face may be a
construction plane's or of another component: not looked at).

#### The point a selection names

- **A point of a sketch**: a selection `5A1BF548` whose pick is not a frame `CC54ECAD` but a
  `D95DBAC0`, beside it a copy `994C518A`, as a sketch line's are `E2CEFD18` and `50AEE8B4`.
  - The pick `D95DBAC0` (37 bytes): the head (15), `00 00 00 00 00 00`, a u64 at 21 = the
    sketch `44A64366`, a u64 at 29 = the point's number in it.
  - The copy `994C518A` (57 or 185 bytes): the head (15), six zero bytes, three f64 at 21 =
    **the point in the component's coordinates, cm**; a u8 at 45: 1 = no placement (57 bytes),
    0 = the sketch's placement follows, a 4 × 4 matrix of f64 in rows (185 bytes); a
    reference to `CB4F4CC2`.
  - In more than 70 picks of `EnderWire-Open-Initial.f3z` the point lies in the plane of the
    matrix. A hole's points are picked by the same pair (250 selections of `1C037A07`).
- **A vertex of a body**: a selection `5662F619` as a face's, with a recipe `7ACC2A03`
  named `vertex_recipe_data` and a copy `C46D3EEB` of 200 bytes (a face's has 190): `00 00`,
  a u64 number, two GUID texts, u32 2, zeros, a reference to `4B31DA1B` (33 bytes, not read).
  The number leads through the list `E55D0457` as a face's does, to a `vertex` record of the
  component's `.smb`: the vertex as it was picked. `Parametric Cable Drag Chain.f3d` 27584
  (selection 27928, copy 27937), `EnderWire-Open-Initial.f3z` 4002, 4082 and 4353.
- What such extrudes do with the point: "Extrude", "An object that is a point".

**Evidence**

- By volume: design 22 of `edf9aa4b088a5212c9fc` (stream 8, set version 9): a block
  230 × 230 × 90 mm; four straight copies (23,0,9)+(0,23,0), (0,23,9)+(0,−23,0),
  (23,0,0)+(0,23,0), (0,23,0)+(0,−23,0); radius 14 mm. The stored solid has 4722302.9968
  mm³ = 4761000 − 4 · 14² · (1 − π/4) · 230, and cylinders of radius 14 mm along y at those
  four edges.
- **Checked by the solids**: of the 41 designs, 14 give exactly the stored solids in
  SolidCraft with each edge set written as a fillet at the middle of each copy
  (`autodesk2sc FILE -o DIR`): designs 22 of `edf9aa4b088a5212c9fc`, 4 and 5 of
  `040eadeda5f3f45a1708`, 14 and 16 of `335772af2ca7f4a37da4`, 5, 23, 29 and 37 of
  `b5492214701c95e8efee`, 4 of `cdd00e3067bc49fe6fc5` (two fillets on three circular
  edges), 4, 23 and 28 of `cf946d50375d1a5db81a`, 27 of `641992bb91ff0366c027` (three
  fillets, 16 edges). They cover the set versions 3, 4, 6 and 9, the selection versions 2
  and 3 and the streams 3, 4 and 8; versions 7 and 10 of the set are read by the same
  layout and confirmed by no solid yet.
- The 27 others: 21 are stopped by a sketch or an extrude before any fillet is read
  (`extrude-header` 10, `sketch-curve` 5, `extrude-sides` 3, `profile-curve` 2,
  `profile-pieces` 1), 1 has stored solids that are not carried over, 2 have a set
  without edges (above), 2 have F = 0 (design 7 of `b5492214701c95e8efee` differs in
  its number of bodies with the chain and without), and in
  `finger shim v4.f3d` SolidCraft refuses Fillet3 (larger than the faces beside its edges
  allow).

#### Chamfer

`tools/fusion_history.py FILE --chamfers`. 2688 chamfers `F757D611` in 542 designs (2574
in a feature list). By stream, class version of the chamfer and of its set: (3, 0, none)
93, (4, 0, none) 200, (4, 2, 0) 63, (4, 2, 2) 109, (5, 2, 2) 546, (7, 2, 2) 10, (8, 2, 2)
1292, (8, 3, 2) 373. 38 of the designs whose features are only sketches, extrudes,
fillets and chamfers hold a chamfer.

**The chamfer, class version 0** (it holds its one set itself), from byte 19: u8 0, u8
flag, with the flag 1 a u32 0; u32 kind; u8 B; three references: the item of the distance
(role `leftDistance`), of the second distance (`rightDistance`), of the angle
(`rotateAngle`), each null when the kind has none; u32 count (1) and references to the
holders `2CA5A1CD`; s16 GUID (36 characters, all zero in most); a list of parts; s16
`Chamfer`, the number (the name as for an extrude), ...

**Class versions 2 and 3**, from byte 19: u8 0, u8 flag, with the flag 1 a u32 0; u32
the kind of corner (1 in 2416 chamfers, 2 in 4, 3 in 3; the rest is laid out as with 1; "A face at
a corner" below; version 0 holds no such number); only in version 3 one more
byte (0 in all 331); u8 B; u32 n and n picks of 10 bytes (u64 pick number, u16 the number
of its set, from 1); u32 count and references to the sets `0D383DB2` (1 set in 2483
chamfers, 2 in 78, 3 in 11, 4 in 2); u32 count and references to the holders (every
holder of every set); s16 GUID (zero, or another in 114 chamfers of 14 designs, e.g.
`3e719767-8690-41ab-9baf-8d54cd2c8acb` in Chamfer of design 7 of `31dcfa06e9a983d63bbc`);
the list of parts; the name. The pick table is empty in the older files (stream 4 and
part of 5: 184 chamfers); where it is filled it has as many picks as the set has
selections in 1552 chamfers of one set of edges, fewer in 183, more in 28; the pick
numbers have gaps. In 13 chamfers a pick names a set number above the count of sets.

**A set `0D383DB2`** is one size with what it is applied to. From byte 19: `00 00`; in
class version 2 a byte L (version 0 has none); a byte X (1 in 13 sets of kind 3, 0 in
every other set: the distance is on the other face, below); three references: the item of the angle (`Rotate Angle`), of the distance (`Distance`;
`Distance 1` with two distances; `leftDistance` in set version 0), of the second distance
(`Distance 2`; `rightDistance`); u32 kind; three references: the holder of the edges, a
second holder, a third (filled once, with the two others null: design 167 of
`fc149a5a7d76ad524c1d`, set 15702); u32 the set's number as the pick table has it (0 in
set version 0 and in part of version 2); two bytes (`00 00` or `01 00` up to stream 5,
`01 00` or `01 01` from 7 on).

- **The kind** agrees with the roles in every set: 1 equal distance (one distance: 2392
  sets), 2 two distances (101), 3 distance and angle (187).
  The angles are 45° in 132, 60° in 22, 65° in 9 sets.
- **What the angle means.** It is the angle between the chamfer and the face that takes the
  distance, at whatever angle the two faces meet, **except 45°: that is the distance on both faces**
  (two equal distances, not the true angle). By the chamfer's own stored face, at edges between
  faces that are not square: another angle than 45° fits as the true one and never as the second
  distance d · tan(a) (70° at faces of 94°, 16 edges, set 85367 of `EnderWire-Open-Initial.f3z`;
  12.4° at 99°, set 1671 of `umbilical_mount_bottom.f3d`; 65° at 90.55° and 90° at 69.3°, sets
  7214 and 1486 of `Prusawire.2026.R1_Modeled_Belts.f3z`); 45° fits as two equal distances and
  never as the true angle (30 edges at 68.8 to 102°, set 13258 of `Motorcycle Suspension
  Linkage.f3d`; 16 at 97.9°, sets 85196 and 91857 of the EnderWire; 1 at 118 to 120°, set 64773
  of `Monitor_5-Zoll.f3d`).
- **Which face takes the distance** (the first of two): **the one to the left of the edge's
  copy**, seen from outside the body with the copy running from its start to its end (a line
  along its vector, a circle the positive way about its normal; of a picked face the edges
  around its kept copy, in their direction there). In numbers: with n a face's outward normal,
  t the edge's direction and w the direction into the face away from the edge, the face with
  w · (n × t) > 0. **With X = 1 it is the other face**, the one to the right. Evidence (X is 0 in all of these sets), by the chamfer's own face
  among the stored ones (a plane along a line, a cone along a circle), computed for both ways:
  in the 60 designs up to 25 MB with two sizes that differ, 42 chamfers have one that fits one
  way only. 40 agree with the rule on every edge: 27 straight edges and 11 circles at an outer
  corner, 3 and 2 at an inner one (602514 of `Handregler_v132.f3d`; w is the way into the face
  there too, not what the two normals of an outer corner would give), and 102 edges of picked faces. The other two,
  223084 and 223184 of `ba_drive_units.f3d` (2.4 and 0.3 mm around a hexagonal pocket), seemed
  to disagree because two bodies touch there and the wrong one's normals were taken; worked
  out by hand both agree (the plane has 2.4, the wall 0.3). By the solids:
  `24wp_16.4-14.4_diameter_test_cone_open.f3d`, `Design 6 v1.f3d` and `head` of `macro keyboard
  v2.f3z` give exactly their stored solids so, and the body behind Chamfer3 of
  `spool_holder_base.f3d` (6 and 4 mm) is the one the file keeps of that step. Ruled out
  before: the order of the recipe's entries, the order of the tags, the larger z of the normal.
  The faces a later chamfer runs between can be missing in the `.smb` and stand in the `.smbh`
  only (Chamfer3, 2605, of `spool_holder_base.f3d`, between the planes of its Chamfer1).
  `Chamfer1 (3)` (5911, set 5931, kind 2) of `5906 Proto Doubler PiCowBell.f3d`: `param_b / 4`
  (0.115 mm) on the end face of the sweep and `param_b / 1.5` (0.30667 mm) on its sides, four edges,
  two of them upright between upright faces: built so, the design is exactly the stored bodies.
  X = 1, by the chamfer's own stored face: in each set that has one it fits the other face and not
  the left one: 1493 (0.1 mm), 1738 and 2292 (2 mm, 60°) and 7221 (2 mm, 65°) of
  `Prusawire.2026.R1_Modeled_Belts.f3z`, 98719 (0.6 mm, 70°) and 24471 (0.75 mm, 35°) of
  `EnderWire-Open-Initial.f3z`.
  98719 (Chamfer1 of `Probe Guard`) is three stored cones round the holes' walls, 0.6 mm high and
  1.648 mm (0.6 · tan 70°) wide. No whole component confirms X = 1 yet: SolidCraft's body after
  that Chamfer1 (three sets) has 1054.0297 mm³ where the file's step has 1054.3459, in each order of
  the sets that makes all three; the cones cross the 0.4 mm chamfers of the second set there, and
  the difference is not explained further.
- **The sign of the normals.** Where bodies touch at the edge, or a face is kept as it was, the
  stored copies of a face do not agree on which way is out. The chamfer's own face settles
  it: its outward normal lies between those of the two faces, at an outer and at an inner corner
  (46928 of `Rover_Full`, 339893 of `ba_drive_units.f3d`, 157131 of `z_carriage_front.f3d`,
  310623 of `EnderWire-Open-Initial.f3z`, 9924 of `Main.f3z`, all with X = 0: read so, each agrees
  with the rule). The copies can also agree and all have the wrong side out: those of the round
  pocket's wall at Chamfer2 of `Watch Mount v1.f3d` (1 mm, 63.4°, a circle of radius 8), each kept
  alone; the chamfer's stored cone fits only the other sign, and so read the chamfer takes the
  52.280 mm³ the file's step takes.
- **An edge's recipe** does not always begin with the edge's two faces: an entry `-1` stands in
  front of them in Chamfer1 of `Bearing Pin` (design 59 of `EnderWire-Open-Initial.f3z`),
  and an entry's tags can be on no stored face (`y_bearing_retainer_x2` of
  `Prusawire.2026.R1_Modele`). A copy of a face kept alone can have the opposite sense of the
  same face of a larger body (the holes, tag `4` 795, of `[a]_heat_set_practice` there).
  A body's face can carry a later step's mark in a tag the recipe has without it: at both edges of
  Chamfer1 48347 of `Screaming Rubber Chicken Mod` (design 15 of `Prusawire.2026.R1_Modeled_Belts.f3z`; 1 and 1.9 mm,
  copies that are ellipses, a flat face met by an elliptical cylinder) the recipe has `3` [519] and
  `1` [519] with `1` [521], the body `3` [519, -565] and `1` [519], `1` [521]. Only the names less the negative
  numbers find both faces with their outward side; without the names, other bodies' faces there have the opposite one.
- **The distance** is the value of the item's parameter (cm): `d4` = `0.4 mm`, 0.04.
- **A face at a corner.** Chamfer 1222 of `issue-18-plant-platform/Plant Platform.f3d`:
  one set of 20 edges, 0.4 mm, on a ring segment with a step at either end (8 arcs about
  the axis, 4 half circles of two notches, 8 lines: the risers' 4, the steps' 2 feet and 2
  top edges). The body stored for it (record 978, key 77) holds 28 faces with the chamfer's
  operation 305: 12 cones, one for each round edge, and 16 planes, 8 for the lines and 8
  more. Three picked edges meet in 8 corners (4 at the top of the steps, 4 at their feet,
  where the foot's edge is concave and the other two are convex): inferred, one face stands
  at each. 
  **The u32 of the header is the kind of corner. 1 is a flat triangle** across the ends of the
  three chamfers: with distance d on edges of directions u1, u2, u3 at right angles that meet in P
  its corners are P + d(ui + uj), where the three planes would meet in P + d/2 (u1 + u2 + u3). Of
  all files 58 chamfers with 1 have a corner of three straight picked edges, in 13 files. Wherever the
  stored solid tells, it has the triangle and not the point, in about 25 chamfers of 9 files:
  `Soft Jaw.f3d` (8 of 8 corners), `deck_panel_rear_m3_countersunk` (4), `z_carriage_rear.f3d` (1),
  `macro keyboard v2.f3z` (2 and 4), `the-circuit-graver-ii v42.f3z` (2), `Rover_Full.f3d` (4),
  `EnderWire-Open-Initial.f3z` and `Prusawire.2026.R1_Modeled_Belts.f3z` (many); never the
  point. The others are cut by a later feature, not at right angles or of two sizes (13365 and
  13707 of `Z_Axis_Stepper_Mounts.f3d`). In `Mount` (1616 of design `a49ab831-...` in
  `EnderWire-Open-Initial.f3z`, 0.4 mm) each chamfer's face is √2 · d² / 4 smaller at each such end
  than with the point; the triangle takes d³ / 12 more.
  **3 is likely a blend**: 16469 of `Case` (design `3de4d23f-...` there, sets of 0.4, 0.2 and 3 mm) has it, the
  design holds no fillet, two of its corners are neither the triangle nor the point, and its
  stored body has a `VBL_SURF`, a surface that blends a corner,
  which the reader of stored solids does not carry over; bodies 1 and 2 of 67284's design in `Direct
  Mount Mod v12.f3z` have it too; 19678 of `Raspberry Pi 5 Case.f3z` (1 mm) shows none.
  Where no three picked edges meet, 3 says nothing: 19678 (the closed loop of a slot) and 67284 (four sets of one edge
  each, 11, 4, 11 and 4 mm, on two bodies) are the plain chamfer, proved by the steps the files keep. **2 is not proved**
  (a mitre, the planes meeting in a point, is the guess): 65419 and 91980 of
  `y_motor_bracket_16T_Pulley` (designs `83e8e032-...` and `f402ba37-...` of
  `Prusawire.2026.R1_Modeled_Belts.f3z`) follow flat outlines, no corner of three edges.
  **Version 0**: none of its 293 chamfers has a corner of three straight picked edges, so
  what it makes there is not known.
- **The second holder** names the faces picked (841 copies `C46D3EEB`; "A face picked for a
  fillet or a chamfer"). 113 sets have only it, 162 have both holders.
- **B and L** are 1 in most: B is 0 in 70 of 2574 chamfers (27 designs, e.g. 9 of the
  chamfers of `front_idler.f3d` of `VoronDesign__Voron-Trident`), L is 0 in 229 of 2324
  sets, about one in ten, as F of a fillet's edge set is. One of them is the tangent chain
  by the look, **not proved**: no design that builds tells them apart (27 components with
  both 1 are the same with the chain and without)
  (`docs/TEST-FILES-WANTED.md`).
- The holders, selections, copies and recipes are a fillet's ("Fillet"). The copies under
  chamfers: 11211 straight, 8309 circular, 841 `C46D3EEB`, 392 `2319971D`, 267
  `98E8921B`; 92 selections have several copies or none, or are of
  class version 1 (not looked at).

**Evidence**

- **Two distances and an angle, by the solids** (written by hand into the rest of the history):
  design 3 of `EnderWire-Open-Initial.f3z` (Chamfer1, 2.4 and 2 mm), designs 59 and 85 there
  (angle 45°) and `[a]_Railstops_x6.f3d` (45°, two sets) give exactly their stored solids.
  An angle other than 45°: "Which face takes the distance" above.
- By volume: design 145 of `fc149a5a7d76ad524c1d` (stream 8, chamfer and set version 2):
  a rod of 8 mm diameter and 320 mm, kind 1, `d4` = `0.4 mm` (role `Distance`), two
  circular copies (centre (0,0,0) and (0,0,32), normal z, radius 0.4, 0 to 2π). The
  stored solid has 16081.0672 mm³ = π · 4² · 320 − 2 · π · (4 · 0.4² − 0.4³ / 3). Design
  19 there (stream 7): 10 mm × 325 mm, the same chamfer: 25520.5478 mm³ = π · 5² · 325 −
  2 · π · (5 · 0.4² − 0.4³ / 3).
- **Checked by the solids**: of the 38 designs, 6 give exactly the stored solids in
  SolidCraft with each set written as a chamfer of its distance at the middle of each
  copy (`autodesk2sc FILE -o DIR`): designs 19, 145 and 159 (48 edges, straight and
  circular in turn, after a fillet) of `fc149a5a7d76ad524c1d`, 1 of
  `0594fe09b788b7a6a823` (four circular edges, selection version 3), 14 (four straight
  edges, 1 mm) and 29 (nine edges, after two fillets) of `a26a26d5165a618d0db8`. They
  cover chamfer version 0 in stream 3 and version 2 with set version 2 in streams 7 and
  8; version 3, set version 0 and streams 4 and 5 are read by the same layout and
  confirmed by no solid yet.
- The 32 others: 24 are stopped by a sketch or an extrude before any chamfer is read
  (`extrude-header` 17, `sketch-curve` 4, `profile-curve`, `extrude-sides`,
  `extrude-taper` 1 each), 3 by a fillet; 1 has a set with face picks only
  (`110mm_y_alignment_spacer.f3d` of `VoronDesign__Voron-Trident`, Chamfer1); in
  `Non_movable_piece.f3d` of `Magum23__DTS-diy-wheel-truing-stand` (and design 2 of
  `15928da57f97a128b916`, the same) SolidCraft refuses Chamfer2, 1.8 mm on two circular
  edges ("the largest distance that fits is 1.502 mm"); design 2 of
  `641992bb91ff0366c027` (and of `cf946d50375d1a5db81a`), a later state of design 14
  above with the same chamfer, builds with the stored volume (2202.3835 against
  2202.3858 mm³) and bounding box but 0.63 mm² more area (3934.27 against 3933.64):
  not explained, the sketch is the lead, not the chamfer.

#### PCBExtrude and PCBHole

The features an electronics design (a board made from a PCB layout) puts into its
components `Board`, `1-copper`, `16-copper`, `1-soldermask` and `16-soldermask`. Classes
`94B9F77E` (version 4) and `2BB91A84` (version 0), both named `PCBExtrude`, and
`3E2187AA` (version 1) `PCBHole`. Samples, all of
`MDMUZAMMIL-19__Fusion-360-CAD-ECAD/Fusion Electronics/` but the last: `Fusion with
Eagle/Tutorial_4/tutorial4 v1.f3d` (the smallest: one board, no copper), `.../Tutorial_1/Schematic
practice v1.f3d`, `.../Tutorial_1/Eagle tutorial video v5.f3d`, `.../Tutorial_2/PCB Module 3D
PCB v1.f3d`, `Tut_1/Tut_1 v5.f3d`, `Game Controller PCB/Game Controller PCB v7.f3d`, and
`adafruit__Adafruit_CAD_Parts/6516 GP8403 I2C DAC/6516 GP8403 I2C DAC.f3d`. No PCBExtrude
is in a feature list; they are found in the timeline, by the item list they end with.

- **Where they stand** (proved, the seven files):
  - `Board`: the extrude `DD405BC2` with the named values `SpecifiedColor` and
    `UserDefinedBodyName` ("Extrude", "The named values"), then one `94B9F77E` (tutorial4)
    or two (the second with a named value `UserDefinedBodyName` = `CopperHoles`), then
    Canvases, and PCBHoles where the board has them (listed in the feature list:
    741, 783, 825, 867 of `Schematic practice`).
  - `1-copper`, `16-copper`: one `2BB91A84` each, nothing else.
  - `1-soldermask`, `16-soldermask`: one `94B9F77E` each, then PCBHoles that no feature
    list holds (1194, 1302, 1410, 1518 of `Schematic practice`).
- **The board's body is the plain extrude's, not the PCBExtrude's** (proved, tutorial4):
  extrude 279 (new body, one side, AlongDistance 1.57 mm) takes the outline of the
  **root's** sketch 180 (a rectangle 24.11 × 17.45 mm of four lines; its profile's pieces
  name sketch 175 of the root) and gives the box 24.11 × 17.45 × 1.57 mm. The stored
  solid `Board` is that box with six through holes: radius 0.508 mm at (3.81, 7.62) and
  (3.81, 5.08), 0.4064 mm at (20.32, 6.35) and (17.78, 6.35), 0.175 mm at (9.2964,
  9.144) and (17.9832, 12.8016). The component's `.smb` blob (`BREP.664a561b...`, no
  body of it is listed) keeps the steps: the outline as a sheet at z 0 (twice) and at
  z 1.57 mm, the box before the cut (6 faces), and **one body of six lumps, the six
  hole cylinders** from z −200 to 200 mm. So `94B9F77E` 305 of a board is the cut of
  its drill holes, and its tool is a body the blob holds.
- **`94B9F77E` of a board** (object 305 of tutorial4, 684 bytes; from offset 19): `00`;
  u8 1; u32 count of named values, each as an extrude's (`SpecifiedBodyColor`, the type
  and layout of `SpecifiedColor`; `UserDefinedBodyName`); an s16 (empty, a GUID in
  `CopperHoles`); u8 0; a reference to a face copy `C46D3EEB` (831: two GUID s16) or none
  (`00`); **u32 kind: 0 the drill holes, 1 the plating `CopperHoles`; u32 N and N entries of
  40 bytes: u32 0, f64 x, f64 y (cm), 20 bytes of zero**; a reference to the root's object
  `369DDC0A` (below); a reference to a part item `F22BC522` that names the feature;
  zeros; an s16 GUID; `00 00 00 01 00 00 00`; that item again; then the common feature
  tail (u32 position, s16 `PCBExtrude`, ..., the state `6CCF41D5`), **a reference to
  the board's extrude**, and the item list.
  - N and the points (proved): 4 in tutorial4, (3.81, 7.62), (3.81, 5.08), (20.32,
    6.35), (17.78, 6.35) mm: exactly the centres of the four larger holes, the pads'
    drills; the two holes of radius 0.175 mm (vias, by the look) are not among them.
    31 in object 305 of `Tut_1 v5.f3d` (1764 bytes = 524 + 31·40), 14 by its length in
    346 of `6516 GP8403` (1085), 0 in 325 of `Schematic practice` (514 bytes: no face
    copy either, `00` in its place) and in its `CopperHoles` record 359.
  - **No radius** (proved by search, tutorial4): none of 0.0508, 0.1016, 0.04064,
    0.08128, 0.0175 (cm, f64 or f32) and neither via centre (0.92964, 1.79832)
    occurs in any object of `BulkStream.dat`; the archive holds no other member but the
    blobs, two images and a `.protein` asset. The holes' sizes, and the vias at all,
    are in the solids only (the tool body and the stored body).
- **`94B9F77E` of a soldermask** (565 of `Schematic practice`, 389 bytes; 399 or 400 in
  the others): u8 1, u32 0 (no named value), an s16 GUID, `00 00`, u32 2, the reference
  to `369DDC0A`, the part item, u32 1 and a reference to a body record `D26351F0`
  (1135: the body it makes), an s16 GUID, the item again, the tail; **no extrude and
  no point**. Its body (blob `BREP.dbf1c54c...`) is the board's outline with its holes,
  52.5 µm thick on the board's face (z 0 to 0.00525 cm; the other side −0.00525 to 0).
  Its `.smb` holds the board's top face as sheets and hole cylinders as tool bodies.
- **`2BB91A84`** (429 of `Schematic practice`, 629 bytes): the colour; u32 count of
  layers, each a reference to a face copy `C46D3EEB`, 8 bytes, two s16 (`1_copper429`,
  `1_copper`; `1_smd_copper429`, `1_smd_copper`); u32 0; u32 count and references to the
  body records it makes (2: the two bodies of `1-copper`, 35 µm each, 8 lumps of
  planes: the traces and pads); an s16 GUID; the tail. No count and no body in 496
  (`16-copper`, 461 bytes: a layer without copper, the component has no body). **No
  curve, point or sketch**: the copper's outlines are in the solids only.
- **`369DDC0A`** (version 16 in ten designs, 18 in `6516 GP8403`; one for a design, in the
  root's item list; 173 in both samples), the design's link to its PCB, by the look. In
  order: the reference to the board's extrude `DD405BC2` (absent in version 18), a byte, f64
  the board's thickness (0.15, 0.157, 0.1067 cm), the reference to the root's outline sketch
  feature `8DA771B7`, **f64 the copper's thickness** (0.0035 cm, 35 µm; 0 in `tutorial2` to
  `tutorial5`, which have no plating), u32 3000 (`b8 0b 00 00`), **the reference to the
  plating's PCBExtrude** (`00` for none), the one to the drill holes' PCBExtrude,
  `01 01 01 01`, ..., two equal s16 of a decimal number, ..., a reference to the feature
  list's `54F9ACE8`, ..., the copper's thickness again.
- **PCBHole `3E2187AA`** (741 of `Schematic practice`, 518 bytes; a hole added to the 3D
  board): references to two `69EE2FA7` and one `F2A7590D` (u32 8, then f64 −9.5, −0.5, 0.15:
  the hole's centre on the board's face, cm; f64 0, 0, 1 the normal there, against the
  hole's direction; the `69EE2FA7` repeat the point), the parameter items `D91D429C` with the
  roles `HoleDepth` (766: 0.1605, past the board's 0.15), `HoleDiameter` (769: 0.6) and
  `TipAngle` (179.9993: a flat end), a `3CDCCC70`, holders `2CA5A1CD` / `5662F619` that name the board's body record
  (358) and face copies. The same hole is one PCBHole in the board (listed) and one in
  each soldermask (unlisted). Not walked field by field.
- **The drill holes' tool is stored, apart from the finished board** (each of the 10 boards
  of the corpus that has points: `Basic_Arduino`, `tutorial2` to `tutorial5`, `Tut_1`, `Game
  Controller PCB`, `PCB Module 3D PCB`, `6516 GP8403`, all but `Schematic practice`, whose
  board has none). The table `5D89B935` gives the board's first `94B9F77E` several operation
  ids; in the component's `.smb` one of them (306 in nine, 308 in `Game Controller PCB`) is
  on whole cylinders along the board's normal whose outward normal points away from the
  axis: the drills, not the walls of holes. They have every hole's place and radius, pads
  and vias alike: 6 in tutorial4, 4 in tutorial2 and 5, 6 in tutorial3, 90 in
  `Basic_Arduino`, 59 in `Tut_1`, 73, 29 and 42 in the others. The finished board stands in
  the `.smbh`. The tool runs from z −200 to 200 mm in all ten. So the feature's input is in
  the file, as a base feature's bodies are. `Tut_1` has 10 slots beside its 49 round holes:
  each tool two half cylinders that face away from each other, two sides and two flat ends.
  - A PCBHole of a board has its own there in the same way: one such cylinder with one of its
    operation ids, from its point along its depth (four each in `Schematic practice` radius
    3 mm, `Basic_Arduino` 1.5 mm, `tutorial2`, `3`, `5` 0.5 mm). In the last three it removes
    nothing: the board's outline has a round opening of radius 0.5008 mm there already, two
    arcs with two flats 0.056 mm long that touch the hole. The finished board's own walls
    carry no PCBHole's number, whether it removed something or not.
    Some of the pairs found by search name two PCBHoles for one id: the table is to be
    walked by its layout, not searched.
  - The second `94B9F77E` (`CopperHoles`; it names the body record it makes) has two
    cylinders for each hole, the drill's radius and one 0.035 mm smaller: the plating, from
    one face of the board to the other. In `Schematic practice` it names no body record, has
    no point and makes nothing.
- **A board is its extrude, less the tool's bars, less its PCBHoles** (proved: SolidCraft
  builds the stored solid so in `tutorial2` to `tutorial5`, `Basic_Arduino`, and `Schematic
  practice`, which has PCBHoles only).
- **The plating is one ring in every drill hole**, slots too, pads and vias alike: its outer
  wall the hole's, its inner one smaller by the copper's thickness of `369DDC0A`, from one
  face of the board to the other, each ring a body of its own. Proved: SolidCraft builds every
  stored body of the board so in the five boards that have copper: `PCB Module 3D PCB` (29
  rings), `6516 GP8403` (42), `Eagle tutorial video` (6), `Game Controller PCB` (73) and
  `Tut_1` (59, ten of them slots).
- **The board's outline can be a derived sketch**: in `Eagle tutorial video` and `Game
  Controller PCB` the board's extrude takes its profile from a sketch `44A64366` (190) that
  no sketch feature names; it refers to the `493A89BA` (188) of a DerivedBaseFeature
  `B1E5B971` (184), which its `8ACBA2E5` (173) made ("A sketch drawn inside a base feature").
- **Open**: the 8 bytes behind a copper layer's face copy; the rest of `369DDC0A`.
- **What follows for an importer**: a PCBExtrude names what it makes or cuts but holds
  no profile: the layout it was made from is not in the file. The drill holes' places and
  sizes come from the stored tool, the plating from them and the copper's thickness; copper
  layers and soldermask have no source but their stored bodies.

#### Hole

`tools/fusion_history.py FILE --holes`. 697 holes `1C037A07` in 195 designs (667 in a
feature list, of 194 designs). The listed ones by stream and class version: (8, 7) 263,
(5, 5) 220, (4, 5) 76, (5, 7) 46, (5, 6) 34, (3, 3) 17, (3, 4) 8, (7, 7) 2, (3, 5) 1.

**Class versions 5 to 7**, from byte 19 (versions 3 and 4 below):

- u8 0; u8 flag; with the flag 1 a u32 count and that many attributes (s8 name, s8 type
  `IntrinsicMetaTypedouble`, f64). The one name seen is
  `SavedHoleDepthInNonDistanceExtentsCase` (cm): it stands in the 66 holes that have no
  depth item and in no other.
- u32 **tap kind**: 0 simple (508), 1 clearance (38), 2 tapped (93). In three holes of
  version 5 the number was **never set**: 275 in 4058 of `Concept Car CAD Project.f3d` and
  of `Form Car Body Concept - Sample.f3d`, 0x3FA0CB59 (the end of an f64 by the look) in
  26871 of `oat_guide_scope.f3z`; the rest has its usual layout and the thread is null.
- four bytes b0 to b3: `01 01 00 00` in 448, `01 01 01 00` in 149, `01 01 00 01` in 20,
  `01 01 01 01` in 18, `00 01 00 00` in 2, `01 00 00 00` in 2 (`Arms_Body v1`). b3 is 1
  in exactly the clearance holes. b2 is 1 in 122 of the 276 holes with a depth in class
  version 5 and in 1 of 284 in version 7, and in 44 of the 66 without a depth (26 of 27
  in version 7, 18 of 18 in version 5, 0 of 21 in version 6): without a depth it says
  **through all**, 0 to a face ("The extent" below); beside a depth it is not understood. b0 and b1
  are not understood (the side of the first and the second distance from its edge by
  the look: they are 0 in holes of placement 2 only, 104430, 104501, 104572 and 104643 of
  `Arms_Body v1`, but no sign of the distances follows them); the four holes stand at their
  stored points and end at their depths in the stored solid.
- u32 1; four s16 texts, empty unless the hole is a clearance hole: the standard (`ISO`,
  `Ansi Metric M Profile`), the fit (`Normal`), the size (`M2.5`), the fastener (`Socket
  Head Cap Screw ISO 4762`).
- u32 **shape**: 0 simple (512), 1 counterbore (95), 2 countersink (32); u8
  **side**: 0 the hole runs against its plane's normal, 1 **along** it ("The side" below);
  u32 **placement**: 0 (429), 1 (158), 2 (52); u32 n and n
  picks of 19 bytes: a reference to an object `CB4F4CC2`, u32 a sketch entity's number,
  u32 0. The picks are the sketch points the hole was put on (252 holes of placement 0
  have them, no other placement has).
- four references, each null when the shape has none: the items of the counterbore's
  depth (role `CBDepth`) and diameter (`CBDiameter`), of the countersink's angle
  (`CSAngle`) and diameter (`CSDiameter`).
- u32 n (1 in 442 holes, 2 in 77, 4 in 79, up to 18) and n references to the **points**
  `69EE2FA7`: one hole is drilled at each. They are as many as the picks, or fewer in
  about 17 holes.
- a reference to the **plane** `F2A7590D`; the item of the depth (`HoleDepth`; null in the
  66 holes without a depth); the item of the diameter (`HoleDiameter`); a reference to
  `3CDCCC70` (the bodies changed).
- six references, null where they do not apply: a second point `69EE2FA7` (134 holes, all
  of placement 1), the items of two distances (`RefDim1`, `RefDim2`), the holders
  `2CA5A1CD` of two edges (placement 2: both edges and distances in 39 holes, the first
  alone in 13), the thread `584D9526` (the 93 tapped holes, no other).
- the item of the tip angle (`TipAngle`): 180° in 241 holes (a flat bottom), below it in
  398 (118° in most).
- then, by class version: 5: an optional reference to a holder, 8 zero bytes (stream 4)
  or 12 (stream 5), u32 1, a reference to a holder; 6: the optional holder, 20 zero bytes,
  u32 1, the holder; 7: u32 n and n holders (0 with a depth, 1 without, 2 once), 20 zero
  bytes, u32 1, the holder. The zero bytes are zero in every hole: **no kind of extent
  stands there**. The last holder names the bodies (its selections are `9716F783`, in
  some `23FD...`). The optional one is there in every hole without a depth and in 144 of
  those of version 5 with one (where b2 is 1); it names a selection `9716F783`
  over a copy `C46D3EEB` or a selection `5662F619`, or is empty. With b2 = 1 (98 of the 210 holes of
  version 5 in 680 files, each with this holder; no other but 8 has it) what it names is a
  **body** (its recipe is a body's), most likely the one the hole is drilled in (not compared).
  What it says of a hole without a depth: "The extent" below.
  **The last holder's bodies are the ones drilled**, no other that lies in the hole's way: Hole1 of
  `Digital Level Holder v7.f3d` goes on through a second body, which the step the file keeps leaves whole;
  drilled in the named one alone the step is met (−150.296 mm³; the other would lose 84.84).
- an s16 GUID (zero; another in tapped holes), the list of parts, s16 `Hole`, the number
  (the name as for an extrude).

**Class version 4** (`Alu_Mount_Adapter.f3d` 759, `Air_Quality_Sensor_Assembly.f3z` 806) is
version 5 without the tap kind: behind the attributes come the four bytes at once. **Class
version 3** (`Halo Assembly.f3z` 36266, 64764, 161816) has no tap kind either, three bytes b0
to b2, no texts (the u32 1 is followed by the shape) and no thread reference: five references
between the bodies changed and the tip angle. Whether a hole of version 3 is tapped is not
said; one of version 4 has the thread. All five end at their depths in the stored solid.

**The point `69EE2FA7`** is laid out by its own class version: three f64, a point in the
component's coordinates (cm), at byte 37 in version 0, 38 in version 1, 42 in versions 2 and
3, and right behind them a u32, its **kind**. In version 1 two f64 stand before it, at 21 and
29: the point's place in the plane, the same two the plane's object holds. Read at byte 42 in
every version (as this section once did) a point of version 0 or 1 is garbage with the kinds
1 and 16777216, which do not exist. The coordinates are those of the component of what was picked:
the point and the plane each name one transform `2DF7DA30`, which carries them to the hole's own.
All 656 points and 463 planes of the 525 `.f3d` below 6 MB name one, the identity but for one
hole: Hole1 of `Brush Mount Spacer` in `Nozzle_Brush_Assembly_for_Kinematic_Mounts_Jaans v5.f3d`
(point 2112, plane 2123, transforms 2164 and 2166: 4.838, −0.306 and 3 mm), picked on a face of
another component; the history equals the stored solid with the point so carried. Holes 9570 (version 1) and 42832 (version 3) of
`MOD_JOINT.f3z`, one hole saved twice, give the same point so. The kinds:

- 10: a sketch point (909 points; exactly the holes with picks; three f64 −1 follow).
- 17: a point on a face (218).
- 6: a point on a face too (25, 22 of them in holes of placement 1): the place is the
  stored point, as the plane's (`pen_to_spring_adapter.f3d` 1607; `umi_pen_end_effector.f3z`
  662, 1607, 2733, 4557, 4892; `Vase.f3d` 2352; `Arms_Body v1.f3d` 50759, 62467, 64373;
  `FlangeCutter.f3z` 6069, 7171: each ends at its depth in the stored solid). What tells it
  from 17 is not known.
- 12: two holes of `oat_guide_scope.f3z`, 26871 and 30089, whose planes have the number 14:
  the point lies on the normal through the plane's point, 2.65 and 2.825 cm off the plane.
  **The hole starts at the stored point**, not in the plane: 26871 has its circles at z 2.65,
  2.95 and 3.25 (counterbore 0.6 deep), 30089 its counterbore's cylinder from 2.825 to 3.225 (0.4
  deep). Built from there each is the step the file keeps behind it (step 11 of `mid_holder` and
  of `front_holder`, with their Bohrung1 through: the table below).

**The plane `F2A7590D`**: u32 8 at byte 21, a point at 25, a unit normal at 49, two f64 at 73
and 81 (the hole's point in the plane), a u32 at 89: 13 under sketch points, 19 under points
on a face, 14 under a point of kind 12. With sketch points the point is on the body's
face, not in the sketch's plane, when the two differ (hole 4960 of design 8 of
`43c180f4a9531a95f395`: point z = 0.6, plane through the origin, the body's faces at
z = ±0.6).

**The side.** The hole runs against the plane's normal from its point, or along it when the
byte behind the shape is 1. `ba_drive_units.f3d` has both on one normal: 317760 (byte 1) is
stored from 0 to +0.14 cm, 317869 (byte 0) from −0.14 to 0. With the byte 1 also
`FlangeCutter.f3z` 5324 (to +3.81), 97342 (+2.54) and 810643 (+5.334), `tangletron-3000.f3z`
22363 (+0.3), `Arms_Body v1.f3d` 97430, `SMBeeHive1.2.f3z` 67131; no hole contradicts it.

**The placements**

- 0: at its points. Sketch points (picks, number 10) or points on a face (17).
- 1: one point and mostly a second point, the centre of the round edge the hole was put on
  (kind 5 in 123 holes, 11 in 2). **The second gives the axis, the first the plane the hole starts
  in**: mostly the second is the same place, or lies elsewhere on the hole's axis (`Design 3 v1.f3d` 815, 1209;
  `[a]_z_tensioner_x4_6mm.f3d` 693; `Arms_Body v1.f3d` 97755, by 21.5 cm;
  `RCM_f360_archive.f3z` 2247, 2291: the depth counts from the first), or is not there (23
  holes, among them `DecorativeVase.f3d` 3061, `Robotito v3.f3z` 29495 and 29546,
  `Arms_Body v1.f3d` 140943, `umi_pen_end_effector.f3z` 3286 and 4094): each ends at its
  depth from the first point in the stored solid. In four holes of the 2925 `.f3d` the second
  lies off the first's axis (`sr42-keyboard.f3d` 26509, tapped, by 0, 0.0578, −0.0071 cm;
  `Prusawire.2026.R1` 5967 and 6022 by 0.02, 41802 by 0.75): the stored solid has the cylinder on
  the second's axis and none on the first's, and 26509 so built is the file's step behind it.
- 2: one point on a face, and its distances `RefDim1` and `RefDim2` from two straight
  edges of that face. Each holder names one selection `5662F619` whose last lead byte is 1
  (`00 00 01` in class version 2, `00 00 00 01` in version 3: 167348 of `FlangeCutter.f3z`; all
  zeros under a fillet or chamfer) and whose copy is the edge `50AEE8B4`
  (start, vector). **The stored point is not always the hole's place**: it can be where the
  hole was first put, and then the place is the point of the plane that has the two distances from the
  two lines, of the four such points the one nearest to the stored point. Hole 607 of
  `Design 8 v1.f3d`: the point (25, 0, −68.301), edge 1 from (25, −20, −93.301) along z
  with 19.091, edge 2 from (25, −20, −43.301) along y with 25; the stored solid has the
  hole's cylinder (radius 10) on the axis y = −0.909, z = −68.301: −20 + 19.091 and
  −43.301 − 25. 167348 likewise: stored at z 2.936875, its cylinder 0.625 in from edge 1
  (y −365.76) and 1.25 in from edge 2 (z 0), at y −364.1725, z 3.175.

  **One edge and one distance** (11 holes of 9 files): the stored point already has the
  distance from the edge, and is the place: `skr_1.3_1.4_bracket_x2.f3d` 453 (2.565 cm),
  `Design 12 v1.f3d` 842 (20), `Design 13 v1.f3d` 1211 (2.4), `pcb_din_clip_x3.f3d` 1926 and
  1945 (0.28), `Concept Car CAD Project.f3d` and `Form Car Body Concept - Sample.f3d` 544 (4),
  `Arms_Body v1.f3d` 34715 and 34773 (3.5): all end at their depths in the stored solid. An
  edge need not lie in the hole's plane, only along it: in 104430 to 104643 of
  `Arms_Body v1.f3d` one of the two lies 0.3985 cm above it. The holder can name a **face**
  instead (its copy is a `C46D3EEB`, its place that of the stored face its recipe `face_recipe_data` names, as for a Mirror's plane):
  `Advance Design 2 v1.f3d` 2722 (10 cm) and `Cardan Joint v1.f3d` 1302 (2 cm).

**The extent** is the depth item, or none. A hole without one goes through all or **to a face**;
the optional holder behind the tip angle and b2 say which, and agree in 119 of the 120 looked at
(designs below 40 MB, class versions 5 to 7):

- b2 = 1, the holder names a **body** (`9716F783`): through all (15 of version 5, 3 of 6, 69 of 7).
- b2 = 0, the holder names a **face** (`5662F619` over a copy `C46D3EEB`, the recipe a
  `face_recipe_data`): the hole ends at that face (21 of version 6, 11 of 7).
- 209006 of design `9.f3d` of `the-circuit-graver-ii v42.f3z` (version 6, b2 = 0) names nothing: open.

`SavedHoleDepthInNonDistanceExtentsCase` is the hole's length to that end when it was last
computed. The distance along the axis from the hole's point to the plane of the named face's
copy equals it in 30 of the 32: Hole6 to Hole10 and the two of 16 and 1 points of `Y-MainBeam` of
`FlangeCutter.f3z` 9.525 mm (321404 and 482760 the last two), 130182 and 130589 of its design
`25.f3d` 1.8974, 22363, 28721 and 30891 of `tangletron-3000.f3z` 3, 5 and 3, 705 of
`Prusawire.2026.R1_Modeled_Belts.f3z` 5.4, and those of `the-circuit-graver-ii v42.f3z` (3.5 to 30).
The other two: 171387 of that file saved 13 where the face lies 12 away, and the stored wall
ends at 12, so the face is right and not the number; and 2944 of `TerminalBlock v3`
(`FlangeCutter.f3z`, tapped, 2 points), whose face leans 5° against the square of the axis: saved
4.1662 mm where the axis meets it at 4.111, the depth at which the whole
circle (radius 0.635) is past the face: 4.1106 + 0.635 · tan 5° = 4.1661. `Y-MainBeam` is a box beam: through all, its holes would
pierce the far wall too (18 441 mm³ less than the stored solid); to the face the
history is the stored solid.

**Evidence**

- `Design 9 v1.f3d` (stream 5, version 5, placement 1): points (−11, −20, 20) with the
  normal (0, −1, 0) and (20, 11, 20) with (1, 0, 0), diameter 7.5; the stored solid has
  cylinders of radius 3.75 along y through x = −11, z = 20 and along x through y = 11,
  z = 20.
- `Chip Hook.f3d`, hole 990: point (8.89, 0, 0), normal (1, 0, 0); the stored solid has a
  cone of half angle 59° on the x axis, running to −x: the tip angle is the drill point's
  full angle (118°).
- **A tapped hole's cylinder is not its diameter parameter but its thread's minor
  diameter**: hole 616 there has `HoleDiameter` 0.202 in (5.1308 mm), the stored cylinder
  a radius of 2.55905 mm (5.1181 mm), and its thread 663 (`1/4-20 UNC`, `1B`) the minor
  diameter 0.51181 cm ("Thread"). By the solids: with that diameter SolidCraft builds the
  stored solid of `rail_mgn05_115mm` and `block_mgn05h` of `the-circuit-graver-ii v42.f3z`
  and of 15 components of `FlangeCutter.f3z` (`X-MotorMount`, `LegUpright`, `Yoke`, ...).
- **By the solids, built by SolidCraft from the history and equal to the stored ones**:
  `Design 9 v1.f3d` (two holes of placement 1 with a depth and a flat bottom),
  `Design 8 v1.f3d` and `Design 11 v1.f3d` (placement 2), the component `PCB` of design 2
  of `d1d000b9f9f6258756fb` (8 holes at sketch points, no depth: through all) and `Heat
  Bed` of its design 91 (7 countersunk holes at sketch points, no depth).
  Also `pen_to_spring_adapter.f3d` (points of kind 6), `Alu_Mount_Adapter.f3d` (class version
  4, points of version 0) and `Design 12 v1.f3d` (one edge and one distance).
- **By hand**, `Design 9 v1.f3d`: each hole (diameter 75 mm, depth 225 mm, flat) runs
  inside a boss of radius 62.5 mm and length 225 mm, so it takes π · 37.5² · 225 =
  994 019.55 mm³. The history rolled to the feature before the holes measures
  14 641 961.087 mm³, after Hole1 13 647 941.537, after Hole2 12 653 921.986: 994 019.550
  less each time, and the stored solid has 12 653 921.986 mm³.
- **b2 = 1 beside a depth does not make the depth void**: the holes of the three designs
  above have it, and their depth is the one the stored solid has (each goes through its
  body, and the depth is that length).
- **A hole shallower than its countersink** is the whole cone, down to the hole's diameter,
  with a flat end there; its depth and its tip angle make nothing. Hole 377774 of
  `OneRing_v2.f3d` (countersink 6 mm and 60°, diameter 1 mm, depth 2 mm, tip 118°, from z =
  −30 mm up): the stored solid has the cone from the circle of radius 3 at z = −30 to one of
  radius 0.5 at z = −25.670, (3 − 0.5) / tan 30° = 4.330 mm, and a plane there. One hole; no
  other of the 30 countersunk ones looked at is so shallow.
- **A hole can go through though its depth ends inside the body; the wall the file keeps
  says so.** Three holes of the corpus, all of version 5 and placement 2, flat, with an end on
  a curved far side, and one point of a fourth; the stored solid is cut right through at each:

  | Hole | diameter, depth | the far side lies |
  | --- | --- | --- |
  | 2722 of `Advance Design 2 v1.f3d` (`Pin`) | 50, 237.37 mm | 237.367 to 240 mm from the point |
  | 2307 of the same (`Slider`) | 120, 181.9 mm | 178.119 to 185.740 mm |
  | 1302 of `Cardan Joint v1.f3d` (`Pin`) | 10, 16 mm | 18.660 to 20 mm |
  | Hole2 of `z_motor_mount_a_x2.f3d`, the point at y −8.433 | 5.4, 8 mm (counterbore 11 by 2.4) | 8 to 8.88 mm, over several faces |

  For each the file keeps a cylinder of the hole's radius on its axis that starts with a flat
  circle at the hole's point (a counterbored one's at the bottom of its counterbore) and ends
  on that far side, past the depth. The fourth has two points: at the other (y 16.567) the wall
  ends flat at the depth, x 11.8795, and at y −8.433 it goes on to x 12.7595 over a flat face, two
  at 45° and the far one. So nothing in the hole's bytes says it, and each point is asked alone;
  with it the bodies are the file's steps up to Chamfer2. No other hole
  has a wall longer than its depth with such an end (996 walls on the axis of a hole that has a
  depth looked at in 115 files; two more end curved, both before the depth: 154025 and 556981
  of `FlangeCutter.f3z`). Written without a depth, SolidCraft builds the three stored solids. What
  makes Fusion go on is not found: the bytes of the hole, its depth item, its plane and its
  point are laid out as those of holes that end at their depth (842 of `Design 12 v1.f3d`, 607 of
  `Design 8 v1.f3d`). Ruled out: a depth counted from where the drill first cuts its full width
  (1302 would still end inside), and "it goes on when it breaks through in part" (1302 does
  not reach the far side).
  **Two more, with a flat far side, behind a gap of the body** (not carried over: they end at
  their depth in the history): Bohrung1 of `mid_holder` and `front_holder` of `oat_guide_scope.f3z`
  (26419, 29637: version 5, 3.4 mm, counterbore 6.5 by 3.4, depth 12 mm) run on to 14 and 13.2 mm.
  The file's step 8 loses 190.90 and 199.98 mm³, with the depth 172.7 and 189.1; written through
  all, steps 8, 9 and 11 are met. The final solid keeps the wall in pieces, 6 to 6.9, 7.1 to 8 and
  11.3 to 14 mm from the point, and 10.5 to 13.2. "A piece of the wall that starts behind a gap
  and ends flat past the depth means through" is **ruled out** as a rule: hole 848 of
  `Advance Design 1 v1.f3d` (150 mm, depth 700) has pieces 0 to 220 and 530 to 750 mm, and its
  history with the depth is already the stored solid.
- **Open**, design 57 of `d1d000b9f9f6258756fb` (counterbored holes with a depth of 20 mm
  through profiles 20 mm thick, tip angle 118°, b2 = 1): `2020 Top Cross Member` builds
  with the stored volume (51 551.48995 against 51 551.48995 mm³) but 0.034 mm² less area
  (61 059.427 against 61 059.461; the holes cross the profile's bore), and `2020 Forward
  Cross Member` builds 298.34 mm³ short (45 471.98 against 45 770.32): two of its holes
  run from z = −10 upwards, two from x = 10 towards −x, each stored with one cylinder of
  radius 2.75 and one of 4.5. Which hole ends earlier in the file than its depth says is
  not found. A drill point's cone and a counterbore with a depth are so far proved by no
  solid.

**Ruled out**: the stored point as the place of every hole of placement 2; the plane's point
in place of a point of version 0 or 1; a kind of extent in the zero bytes behind the tip
angle; the diameter parameter as the diameter of a
tapped hole.

#### Thread

402 threads `584D9526` in 66 designs (the corpus, 723 files read). By (stream version,
class version): (8, 5) 302, (5, 2) 82, (5, 3) 7, (4, 2) 5, (5, 4) 5, (3, 0) 1. The 401 of
class version 2 to 5 read as below; the one of class version 0 (`324 NEMA-17 Stepper
Motor.f3d`, object 1529, a stream whose references carry the class text) does not. From
byte 19:

- u8 0; u8, 1 in 253 and 0 in 148, with 1 a u32 count that is 0 everywhere (the list of
  named values a hole has in this place).
- f64 the **angle of the profile**, degrees: 60 in most; 30 in `leadscrew_nut_small v0` of
  `the-circuit-graver-ii v42.f3z` (573, `TR8x1.5`, `7H`), 29 (4087, `7/8`, `2G`) and 55 (10124,
  `G 1/16-28`, `A`) in `Optical Path.f3z`, 55 too in `Extruder Swiveling Drag Chain v15.f3z` (5931).
- u8 **external**: 1 with the classes `6g` and `3A` (49), 0 with `6H`, `3B`, `2B`, `1B`
  (352).
- class version 4 and 5 only: a u32 count and that many entries of 16 bytes, two u64
  each (for instance (1, 83457) and (6, 83458)). 0 entries in 265, 6 in 36, 1 in 6 (the
  modelled `M39x2` threads of the six PrintNC files). Not understood.
- s16 **class** (`6H`); s16 **designation** (`M6x1`, `3/8-16 UNC`, `10-32 UNF`: a
  numbered size carries no `#`); class version 5 only: a second s16 that always holds the
  designation, while the first is empty there in 248 of 302 and equal in the others; s16
  size (`6.0`, `0.375`); s16 the standard: `ISO Metric profile` 340, `ANSI Unified Screw
  Threads` 58, `ANSI Metric M Profile` 2, `GB Metric profile` 1; with the other angles `ISO Metric
  Trapezoidal Threads` (30), `ACME Screw Threads` (29), `BSP Pipe Threads` (55).
- u8 **full length**: 1 in 374, 0 in 27. In class version 2 the two items below are null
  with 1 and set with 0; in the later versions they are always set.
- u32 1 (137) or 2 (264); every thread of a tapped hole has 2: **which end** of its face a
  thread over a part of the length is at, 2 the start (the end the stored cylinder's axis
  points away from), 1 the far end ("A modelled thread cuts its groove" below).
- f64 **major diameter**, f64 **minor diameter** (cm); u8 **modelled** (1 in 46, 0 in
  355); f64 **pitch**, f64 pitch diameter (cm; minor < pitch diameter < major in all
  401). `Caliper Bracket.f3d`, thread 439: `3/8-16 UNC`, `3B`, 0.9525, 0.794004, cosmetic,
  0.15875 (1/16 in), 0.854964. The diameters are the class's limits, not the nominal size:
  `M6x1` `6H` has 0.6147 and 0.5035, `M6x1` `6g` 0.5884 and 0.47435.
- a reference to the tapped hole `1C037A07` (68; null in the others), two references to
  items `D91D429C`: the parameters with the roles `ThreadLength` and `ThreadOffset` (cm; the
  offset is 0 in every modelled thread looked at).
- u8 1 and 40 zero bytes (all 401).
- u32 count and that many references to holders `2CA5A1CD`, one for each **face**: 1 in
  158, 2 in 73, 4 in 65, 6 in 44, 5 in 30, 7 in 12, 9 in 12, 14 in 6, 3 in 1. A holder
  lists one selection `5662F619`, which names a recipe `7ACC2A03` ("The face a selection
  names") and a body record `D26351F0` and holds no point. The two tapped holes' threads of
  `Optical Path.f3z` (4087 and 10124) name the **body** in place of a face (`9716F783`, recipe
  `body_recipe_data`): the thread is on the walls of its hole.
- s16 GUID (zeros in the 207 threads that are no hole's and stand in a feature list; set
  in the other 194), 3 zero bytes, u32 count and the references to the parts (the holders
  and their selections, and more), u32 (`ffffffff` or a number), s16 `Thread` (`Filetage`
  once), then the number, the user's name, the states and the item list as in every
  feature.

Where they stand: 244 in a feature list (203 cosmetic, 40 modelled, the one not read), 68
a tapped hole's and in no list (62 cosmetic, 6 modelled), 90 neither (all cosmetic). A
component's timeline holds a tapped hole's thread all the same, behind the hole (all 88
tapped holes that were read in 24 files). 42
files hold cosmetic threads only, 23 a modelled one.

**Evidence for the modelled byte**: of the 63 files up to 60 MB, the 20 with a thread
whose byte is 1 that had been read at that time all store helix curves (`helix_spl_line`,
`helix_int_cur`) in their blobs; 36 files whose threads all have 0 store none. Seven
with 0 stored helices: the six PrintNC files, whose `M39x2` threads (byte 1) the layout
did not read then, and `Arms_Body v1.f3d` (jcristancho2002, Hybrid-Air-land-Robot), three
of whose threads were not read then either; neither was looked at again. `nut+bolt
v1.f3d`: threads 415 (`M20x2.5`, `6H`) and 912 (`M30x3.5`, `6g`) have 1, and its solids
have helices.

**A cosmetic thread sets its face to the thread's size.** The face is a cylinder with
the recipe's tags, and the design keeps a copy of it from before the thread and one from
after it, with the same tags: the first has the radius the earlier features gave it, the
second half the minor diameter in a bore and half the major diameter on a shaft, and the
final solid has the second. `Caliper Bracket.f3d` thread 439 (`3/8-16 UNC`, `3B`, minor
0.794004 cm): radius 3.96875 mm (the sketch's 5/16 in circle) and 3.97002 mm; the
history with the face moved by 0.00127 mm gives the stored volume 8374.527728 mm³, without
it another volume. `New assembly.f3z` component `420mm t8 leadscrew` (`M8x1.25`, `6g`,
major 0.7866 cm): radius 4 mm and 3.933 mm, and the history with the face moved in by
0.067 mm gives the stored solid. **A thread that is not over the whole length sets the
whole face all the same**: `Pen Cap` of `CAM Turning Pen Assembly.f3d` (`Thread1`, length
0.5 in from an offset of 0): in the state after the revolve the bore has radius 5.7531 mm,
in the state after the thread 5.36829 mm, both from y -45.688 to -96.7 mm ("The history
behind the model"). **The copies a later pattern makes of the hole have the thread's size
too**: in `YFrame` of `PrintNC V4 Woodcutter V4.0.38.f3d` 5 holes of `Extrude7` have an
`M6x1`, and all 15 holes after `R-Pattern1` are stored with radius 2.5175 mm, not 3; so are the
copies of `Extrude4` (2.117 and 2.5175 mm). **A hole through two walls has two faces under
the same tags** (`XGantry` there, `LegUpright` of `FlangeCutter.f3z`): the copy the thread's
selection keeps tells which one it is on. **A feature after the thread keeps the face it
picked as it was before**: MoveFace2 of `2Z Tram Plate` (`PrintNC V4 Metalcutter
V4.0.39-B1.f3d`) picks a cylinder the body has with the thread's radius by a copy with the
sketch's.

**A modelled thread cuts its groove into that face.** The face is first set to its size as
a cosmetic thread's: a shaft's to the major diameter, a bore's to the minor one, over its
whole length. The groove is right-handed in every solid looked at (where a left hand would be
kept is not known), its section a trapezoid whose flanks lean by half the profile's angle to each side, exactly half a pitch
wide at the stored pitch diameter and from the minor to the major diameter: `boltP1` of
`nut-bolt assembly v4.f3d` built so has the area 310.938152 mm² and the volume 154.0695 mm³,
stored are 310.938156 and 154.069476. With 29 degrees the same: the ACME bore 4087 of `Optical
Path.f3z` (diameters 22.987, 18.0975 and 20.3378 mm, pitch 4.2333) has a stored root 1.4315 mm wide
(z 35.60923 to 37.04077) and a crest of 1.5373 mm, so 2.6960 for the groove there. Its place: at the end of the face that the stored
cylinder's axis points away from (the start) the middle of the groove lies, seen from the
axis, along -(axis × major) on a shaft and +(axis × major) in a bore, `major` being the
stored cylinder's reference direction. The start is that of the face as it is once it has the
thread's size: at a chamfer the size moves its end (`M3x8 SHCS` below: from 7.7 to 7.7365 mm).
Most files keep no copy of the face at that size, only the one before the thread.
**The thread's face can be a copy from before a chamfer at its end**: Filetage1 of `Component` in
`Closed_Exhaust_Plate_MM.f3d` keeps the cylinder in its full length, Chanfrein2 before it cut a
cone at the end. The groove ends where that cone begins on the thread's size. The cone stands only
in the steps of the `.smbh`, there already with the thread's radius. Built so the body is the
file's at step 26 (29798.6602 mm³); run on past the cone the groove takes 1.39 mm³ too much.
A thread over a part of the face covers `ThreadLength` at the end the u32 names: with 2
`bolt` of `nut+bolt v1.f3d`, 0 to 30 of 70 mm; with 1 `Thread2` of `butane torch v2.f3z`
(object 1955), 36 to 40 of 40 mm, and `M3x40 SHCS`. The groove's angle follows from the
face's start in both cases, not from the end the thread is at.
**The groove ends flat**, on a plane across the axis, at both ends of what the thread covers,
also where the solid goes on: the screw `M3x8 SHCS` of `Prusawire.2026.R1_Modeled_Belts.f3z`
has helix ends on z 0 (under the head) and z 7.7365, where its tip's chamfer begins, and the
chamfer's cone is whole; `M3x40 SHCS` there has them at 21.7365 and 39.7365 for a length of
18 mm.

**One file's groove is wider than its record says**: `Minolta 2006-3309-2 v9.f3d`, Thread1 (object
360, `M7x0.5` `6g`, diameters 6.927, 6.3505 and 6.6127 mm). Its stored crest is
0.0625 mm wide, exactly an eighth of the pitch, its root 0.1047; half a pitch at 6.6127 gives 0.0686
and 0.0986. Built with a crest of pitch / 8 the body is the file's step 4 (106.9736 mm³, 275.1188
mm²), and so is each step up to Extrude7. The crest and root of `boltP1`, of `bolt` in `nut+bolt
v1.f3d`, and of the threads of `ToolsSet.f3d`, `prop_v2.f3d` and `Bottle Sample.f3d` (crests 0.141 to
0.145 of the pitch) follow the pitch diameter. No field of the record tells the two apart; the width
could be read off the stored face of the crest.

**Not found**: the hand (no field that differs was seen: the corpus may hold no
left-handed thread), the u32 1 / 2, the 16-byte entries, the roles of the two items.

#### Combine

Class `2A94257F`, class version 1 in every design; `python3 -I tools/fusion_history.py FILE
--combines` prints what follows. All 1264 Combines the feature lists of the corpus hold
read to their GUID with it (490 components, 257 designs).

From byte 19: u8 0; u8 flag (1: a u32 count of attributes, 0 seen); **u32 the operation**;
u32 count and that many references (to RemoveBody objects `4A782808` or null: "the list in
front"); **u8 keep tools**; **u8 new component**; u32 count of (a reference to a `2E3AC990`
or null, a u64 number); then lists (u32 count, references) up to an s16 GUID; three bytes
0 (1264 of 1264); the list of its parts, a number, the name and the common tail.

- **The lists**: the first holds one holder `2CA5A1CD` for each **tool**, the last exactly
  one holder, the **target**; between them two or three lists of body records `D26351F0`
  (not by stream version). The last of these holds the tools when they are not kept (755
  of 894; with keep tools it does not, 336 of 370); another holds the body records of
  bodies the Combine itself makes (a cut that splits its target: record 1136 of `Design 7
  v2.f3d`).
- **A holder names a body**: u8 0; u8 flag, with 1 a u32 count of attributes (s8 name
  `DcFeatureOperationIdFlag`, s8 type `IntrinsicMetaTypeuint64`, u64: the number the
  Combine's pair list gives); u32 count and the references, one **selection `9716F783`**,
  which refers to one **body record**. Body record: `00 00`; its GUID (s16, s8 in older
  streams); two bytes; a reference to the body `D3937028`; a reference to the feature that
  made it; s8 `259`; ...; its owner `C3423E04`. So a body is named by the record of the
  feature that made it, not by the blob. Of the selections, 99 tools are of class
  `5A1BF548` and 94 tools and 17 targets name no body record (10 name two): bodies Fusion
  no longer finds, or of a linked design.
- **Every tool is kept as it was picked.** Its selection, of either class, refers to a copy
  `C46D3EEB` whose number (the u64 at byte 21) stands in the list `E55D0457` of a `.smb` of
  the Combine's component; the record at that place (#1 to #n, "A base feature's own body")
  is the tool's body. The 27 files up to 60 MB with a tool or target that names no record:
  each of 1237 tools is kept, whether its record is known (970) or not (267); of 462 targets 3
  are (all with `ENTITY_REFERENCE_LOST_USE_CACHE`). A number is one of its component only: several
  components' lists hold the same.
  - **The body is in the coordinates of the tool's own component**, the holder's transform
    the way to the Combine's (below). `Spur Gear (26 teeth)` of `Case_Revision 1 v14.f3d` (4435,
    turned by 35° and shifted) is built exactly from the copy with the transform; left where
    it lies the tool misses the edge a later fillet rounds.
  - By the solids, built exactly from the copies: `Pin` of `Cardan Joint v1.f3d`; `LHS output`,
    `RHS output` and `coupler` of `tangletron-3000.f3z` (selections `5A1BF548`); `top magnet
    holder` of `macro keyboard v2.f3z` (a tool of a linked design).
  - `base cover spring loader` of `macro keyboard v2.f3z`: Combine 2931 cuts with the same
    tool at the same place as 2869 before it, so it removes nothing, without a message.
- **The operation**: 0 join 765, 1 cut 495, 2 intersect, four times (proved by Combine3,
  object 7908, of `Extruder Swiveling Drag Chain v15.f3z`: step 31 keeps two copies of a body of
  12332.76 mm³ and a box; step 32 leaves 8463.84 of the first, and Combine2, a cut of the second by
  the same box, 3868.92 at step 33: together the whole; the others: `out/fusion-extracted/d298efa5cb46fa5474c3/4.f3d`, `fc149a5a7d76ad524c1d/155.f3d`,
  `946b88961450785ccaed/7.f3d`, `TinyEngineer.f3d`). By (operation, keep tools, new
  component): (0,0,0) 713; (1,1,0) 326; (1,0,0) 167; (0,1,0) 39; (0,0,1) 11; (2,0,0) 3;
  (1,1,1) 2; (0,1,1) 2; (2,1,0) 1. Tools: one 923, two 130, three 46, four 44, five 25, up
  to 24.
  - Cut, proved on stored solids: `Design 7 v2.f3d` (cut, tools kept): SolidCraft finds
    nothing common to the stored target (5 726 936.026 mm³) and the stored tool
    (88 815 341.85 mm³), and the target lies in two pieces either side of it.
  - Join with the tools kept: `doudar__SmartSpin2k`, `bike mount v4.f3d`, Combine 6188:
    the stored target (18 709.1232 mm³) and the kept tool have 7155.1769 mm³ in common,
    the tool's whole volume, and both are stored.
  - Join by a built history: the component `servo` of
    `out/fusion-extracted/33077559a6a90050cd05/9.f3d` (two sketches, four extrudes, one
    Combine joining the body of Extrude2 to that of Extrude1) builds in SolidCraft exactly
    the stored body of the target's record (34 051.1448 mm³).
- **A tool that is not kept stays in the blob as it last was.** In that component the blob
  lists and stores two bodies: the target (34 051.1448 mm³) and the tool (33 938.0475 mm³,
  the same box but 4 mm lower); the difference is the cylinder of 3 mm radius and 4 mm
  height the target was before, 36π = 113.0973 mm³. In `46.f3d` (above) the target
  (2259.0197 mm³) is stored beside its three tools (563.0546, 1329.3068, 46.3876 mm³),
  all inside its box. The same design `9.f3d` stores 146 such bodies (the teeth of its
  pulleys, patterned and joined).
- **The two bytes of a body record**: the first is 1 on a body that is gone. Tools not
  kept: `01 01` 6812 of 6812; tools kept `00 01` 277, `01 01` 82, `00 00` 31, `01 00` 14;
  targets `00 01` 630, `01 01` 539, `00 00` 46, `01 00` 32 (a kept tool or a target with 1:
  used up or removed by a later feature, not checked one by one). The second byte is not
  understood (visibility is a lead).
- **A Combine that is not in effect uses up nothing**; its own flags say so ("Suppressed and
  rolled back"), not the byte of its tools. 23 of 346 Combines of the 78 files with a feature
  not in effect, read in 7 files:
  - 10 suppressed, all in `the-circuit-graver-ii v42.f3z` (8763, 9290, 237693, ...): their 120
    tools have the byte 1, but no blob stores one of them. Each was made by a feature that is
    itself suppressed (115 of `11F1A5CE`, 5 of `DD405BC2`): never made, not used up. The target
    of the five cuts has the byte 0 and is stored.
  - 13 rolled back: the tools that are stored have the byte 0, also those of Combines that keep
    no tools (9 of 9, `umi_pen_end_effector.f3z` 3262, `Minolta 2006-3309-2 v9.f3d` 1843), but
    one that a Combine keeping its tools names; the 4 others with the byte 1 are not stored.
  - Against that the tools of the Combines in effect in those files: 263 of 263 with the byte 1
    and stored as they last were.
  - No sample: a suppressed Combine whose tools were made by features in effect.
- **Bodies of another component** (680 files up to 80 MB: 326 Combines in 74 files name
  one, 11 of them with a new component). It is always a **tool, never the target**, but where
  the result goes into a new component (next point).
  - Its place: the holder's transform `2DF7DA30` is the way from the tool's component into
    the Combine's (491 moved, 489 the identity; the Combine's own bodies have the
    identity), as for a sketch of another component. The direction by the stored solids of
    kept tools: a cylinder of `Axle v1` lies on the target's of the Combine 14101 of `Form Car
    Body Concept - Sample.f3d`, one of `M5 1mm Spacer` on the `Stepper` parts of the Combine
    355755 of `ba_drive_units.f3d` (both turned and shifted), by the transform only, not by
    its inverse and not unmoved.
  - Tools kept: the GUID is zero and the list in front empty (195 of 197); the tool's
    record says it is there (`00 01` 214, `01 01` 6, `00 00` 3).
  - Tools not kept: the GUID is set and the list in front holds **one RemoveBody for each
    tool** (118 Combines, 757 tools, every record `01 01`). That RemoveBody belongs to the
    *tool's* component, is in no feature list, stands in the timeline directly behind the
    Combine and names the tool's record: object 3624 at place 139 behind 3599 at 138 in
    `single chanel middle bit.f3d`, 921 at 119 behind 896 in `torch extender.f3d`, 65829 in
    `Yesoul S3.f3d`. A null entry goes with a tool whose holder names no record (896 of
    `single chanel middle bit.f3d`).
  - By (operation, tools kept): (1,1) 188, (0,0) 78, (1,0) 40, (0,1) 9. Tools of one
    Combine: one 248, two 28, up to 24. Their makers: `D7015B81` 520, an extrude 241,
    a Mirror 120, a pattern `AE12AD3F` 32, a Combine 23, `F193B033` 14. One Combine can name
    the same body once for each occurrence of its component, each holder with its own
    transform (18735 of `quadruped-v2-may-2026.f3z`: 309 tools, 195 places).
  - 75 more have the GUID or the list in front and no such body found: 60 with a tool that
    names no record, 10 one that names two, 5 with bodies of their own only.
  - By the solids, built exactly: `Pin` of `Cardan Joint v1.f3d` (cut, tool kept, identity) and
    `Spur Gear (26 teeth)` of `Case_Revision 1 v14.f3d` (4435: cut, tool used up, turned by 35°
    and shifted).
- **The result in a new component** (u8 new component 1; 14 of the 15 looked at): the Combine
  is the **first feature of the new component**, by its item list; its target and its tools are
  all bodies of other components (or, used up, name no record: `HIPLEG_real` of
  `quadruped-v1-urdf-source.f3d`, 7604).
  - The new component's `.smb` keeps **a copy of the target as of each tool**, found by the
    same number in its `E55D0457`; the target's holder has a transform too (the identity in 12,
    152 bytes in 1937 of `round_hydrogel_mould_smaller v5.f3d` and in 5522 of
    `multi_channel_assembled_v3.f3z`).
  - The body records it made are the new component's (owner and maker): one, and two for the
    joins 237 and 121831 of `ROBOTIC ARM.f3z`, whose three bodies are two pieces; later features
    name the result by them.
  - Tools not kept: the list in front holds one RemoveBody for each tool, in the tools' order
    (6 Combines, 15 tools: 3245, 6174 and 1636 of `entire assembly v5.f3z`, 14272 and 21726 of
    `HapCompass.f3z`, 5522), and is empty where tools and target name no record (7604, 237,
    121831). **None names the target**: that body stays in its own component, unchanged (its
    record's first byte is 00 in 5 of the 6; 1636's says gone).
  - By the solids, built exactly from the copies: both `Component` of `Minolta 2006-3309-2
    v9.f3d` (2491, 3114: a cylinder joined with five extrudes, tools kept).
- **Who made the bodies** (where a record is named): targets by an extrude of the
  component with one record 576, with two or more 89, by a base feature outside the list
  157; tools mostly by patterns (`AE12AD3F`, `11F1A5CE`), `B1E5B971` outside the list 815,
  extrudes with one record 432, base features of other components 412.
- Open: which lump of an extrude that makes several bodies has which
  record where its profile has not one entry for each body ("Which record is which lump"),
  and the same for a revolve; the second byte of a body record; the pairs' numbers and `2E3AC990`; a
  target that names no record (`docs/TEST-FILES-WANTED.md` 15).

#### RemoveBody

Class `4A782808`, class version 0, in feature lists 595 times (each design of an archive
counted); samples `Ahmedshaikh77__Fusion-360/Basic Designs/Design 7 v2.f3d` (object 1140, the
smallest file), `Prusawire.2026.R1_Modeled_Belts.f3z` design `19f3a655` (object 6834).

- **The record**, after the header: u8 0; u8 0 (470) or 1 with a u32 0 behind it (125);
  a reference to a **holder `2CA5A1CD`**; an s16 GUID (zeros, but where a
  ComponentFromBodies or a paste made it); u32 2 and references to the same holder and its
  selection; `ff ff ff ff`; the name (`RemoveBody`, u32 number, the user name
  `RemoveBody-Body3`: the removed body's name); the common end, the last reference being the
  item list of the component. Nothing else: no option, no second body.
- **The body removed is the one the holder names**, as a Combine's holder does: one
  selection `9716F783` of one body record `D26351F0` (595 of 595). The record's maker is
  the feature that made the body, of the same component (595 of 595): an extrude 155 (25 of
  them made several bodies), a Split `65CA3206` 200, a base feature 112, `B1E5B971` 25, a
  circular or rectangular pattern 30, a Combine that cut its target in pieces 14, others less.
  It stands in front of the RemoveBody in the feature list, or (104: base features,
  derived ones `B1E5B971`, Split) in no feature list: then the timeline holds it in front of the
  RemoveBody (`M6x12 (8)` of `PrintNC V4 Metalcutter V4.0.38.f3d`: a derived base feature of
  four bodies, two of them removed, no other feature).
- **The body's record says it is gone**: first byte 1 in 594 (`01 01` 501, `01 00` 93). The one
  with `00 01` is object 6834: its body is still in the design, though the RemoveBody
  is in the feature list; near its end the byte triple between two references is `01 01 01`,
  not `00 00 00` or `01 00 00`. The triple is not the reason alone: `01 01 01` stands also in one
  whose body is gone.
- **The blob still lists and stores the body as it last was** (584 of 595 in the `.smbh`; 11
  body objects are in no named blob's list).
- Later features seldom name a removed body: four extrudes of `Left Finger BioMech Prosthesis V2
  beta.f3d`, and a second RemoveBody of the same body in `Monitor_5-Zoll.f3d`. Not looked at.
- RemoveBody objects outside the feature list have the same record and belong to a ComponentFromBodies or a PasteBodies
  (below), or are named by a Combine.

#### ComponentFromBodies

A feature `56225BC7` (class version 1; named `Body->Comp`, `Körper->Berechn`, or without
a name) moves bodies of its component into a new component: 663 in 158 designs of 99
files, every one in the feature list. Sample: `Lab-05-build-a-bottom-up-component-assembly/4-2
Sample File.f3d` (823 objects; four of them: 623, 733, 1164, 1274).

- **The record** (object 623, 349 bytes), after the header: `00 00`; u32 1; a reference to
  its **holder** `2CA5A1CD` (630), whose one selection `9716F783` (633) names the **body
  records of the bodies it takes** ("Combine": 416, the record of the body the parent's
  Extrude 371 made); a reference to **the base feature `D7015B81` of the new component**
  (624, in the item list of the component 561); u32 0; u32 1 and a reference to a
  **RemoveBody** `4A782808` (637); 12 zero bytes; an s16 GUID, the same text the base
  feature holds in front of its name; `00 00 00`; u32 2 and references to the holder and
  its selection; `ff ff ff ff`; the name and the common end of a feature, with a list of
  the feature itself and its RemoveBody; the last reference is the item list of **the
  component the bodies are taken from** (28, the root's). The record holds no matrix and
  no reference to an occurrence.
- **A second form** (121 of the 663; `radial-engine/3d-printable-radial-engine-final-f3d.f3d`,
  object 456, 483 bytes): where the sample has u32 0, u32 1, there is u32 0 and a counted
  list of entries that end in references to the component and to a body object
  (`... 01 01 00 00 00`, component 3, body 326; then one with the component alone); then
  `01`, u32 1, the RemoveBody; u32 1 and a reference to a feature `221EA5C3`
  (`ReparentDecal`: the base feature, a holder of the same kind; the timeline does not
  list it either); 24 zero bytes; the GUID and the rest as above. Its entries are not
  decoded. Of the 542 records of the first form, 146 have an empty list behind the GUID
  and no name, and in 117 the 12 bytes are not zero (not looked at).
- **What it names, over the corpus**: one base feature and one RemoveBody each (663 of
  663); the holder has one selection, of one body record in 661, of five in one
  (`itsebuka__3-DOF-Robotic-Arm/ROBOTIC ARM.f3z`, object 102189), of none in one
  (`helicopter-gearbox/MGB_3.f3z`, object 199032).
- **The RemoveBody** is no entry of the feature list; its last reference is the item list
  of the component the bodies leave, and its own holder and selection name the same body
  records (663 of 663). Its name is `RemoveBody`, its user name `RemoveBody-Body1`.
- **In the timeline** the feature is followed by what it made, none of it in the feature
  list (the sample, places 22 to 28): CreateComponent `78B9DEFC` (612), the component's
  `54F9ACE8` (618), the new component's base feature (624), the RemoveBody (637).
- **The body is stored twice.** The record of the body that left has the pair `01 01`
  (655 of 666; `01 00` 10; `00 01`, not gone, 1: one of the five of the robot arm), and
  **the `.smbh` of the component it left still lists the body** (665 of 666), as it was
  when it left. The new component's base feature holds the body as any base feature does
  ("Base features": its record's pair `00 01` in 636, `01 01` in 25: moved on or used up
  later; its `.smbh` and `.smb` list its two body objects). In the sample the root's
  `.smbh` lists the four bodies that left (keys 859, 860, 1333, 1334) and nothing else,
  and each is the solid its new component stores (the STEP files of the two are of one
  size). So a body whose record is gone and which a ComponentFromBodies names is not a
  body of the component whose blob lists it.
- **Where the body stands**: the new component's body is in that component's coordinates.
  In the sample every occurrence of a new component is the identity and the two copies
  lie on each other, and so over the corpus: see "Coordinates" below.
- **Who made the bodies that left** (the maker of the record, 666 bodies): an extrude
  392, a base feature 109 (bodies that were moved or imported before), `D1728651` 55,
  Split `65CA3206` 36, `E3849A15` 20, Combine 11, `6AA4C36C` 8, `AE12AD3F` 8, `FCBB1707` 5,
  Box `F193B033` 5, others 17. What else made it: "The features of a moved body" below.
- **The new component's features**: 371 of the 663 new components (78 files) hold no
  listed feature: the base feature alone 283, with JointOrigin 70, with Chamfer and
  `D087EFE5` 5, with Hole and `AE12AD3F` 4, with RemoveBody, Extrude or Fillet 9, all
  outside the feature list ("Features the feature list leaves out"). The others hold
  listed features behind the base feature (Extrude, Hole, Fillet, Combine, Move, further
  base features).
- **Coordinates (proved by the points).** The vertices of the body in the old component's
  history blob against those of the new component's body, within 2e-5 cm, for 661 of the 666
  bodies: where no later feature of the new component has a face on the body, 422 are the
  same point for point and 8 are not, and in each of the 8 a Move of the new component names
  the body (`BiomecanichalLegProsthesisPrototype.f3d`, `Wheel truing stand (copy).f3z` mover
  1902, `torch extender.f3d` in `butane torch v2.f3z`); the rest have later features and differ.
  So there is **no matrix between the two components**: a sketch or a feature of the old one
  stands in the new one with its numbers unchanged, whatever the occurrence's placement.
- **The features of a moved body** (the rule; its evidence is the next point). For
  the body record the mover's holder names, and the mover's place in the feature list:
  1. the record's maker;
  2. every feature in front of the mover whose selection names the record as what it
     changes: `9716F783` of an extrude or revolve that joins or cuts, of a Combine (its
     target), hole, Split, Shell, Scale, Move; `5662F619` (a face or an edge of the record)
     of a Fillet, Chamfer, DeleteFace, Draft, OffsetFaces, MoveFace, Shell, Thread, Emboss;
     `5A1BF548` of a pattern or mirror of features;
  3. the same again for each body that went into it: a Combine's tools (up to the Combine),
     the other records a joining extrude names, the source of the Mirror, pattern or Split
     that made it;
  4. where the maker is a base feature that an earlier mover filled, the same for that
     mover's record, in the third component.

  The order is the feature list's. A feature that names the record and **does not change
  it** (features in front of a move; with a face on the body): sketches 732 (0), WorkPlane 41
  (0), WorkAxis 10 (0), patterns of components 20 (0), PasteBodies 14 (0), another
  ComponentFromBodies 3 (0), the Combine whose tool it is 54 (0), an extrude that names only
  its face, as start, end or profile, 25 (9), a Mirror whose source it is 53 (8: the copy was
  joined to it). A Move leaves no tag and does count.
- **Checked by the tags**: each face's operation ids ("The operations of a face"), put
  through the table, name features of this chain only in 644 of 666 bodies. The 22 others are
  not explained (`ROBOTIC ARM.f3z` mover 102189, `Micro Class Drone.f3d` 55281, `Optical
  Path.f3z` 15125, `Raspberry Pi 5 Case.f3z` 42665, `Prusawire` 5112). The maker is on the
  faces in 652 of 664. A changer of the chain without a face is no contradiction: later
  features took its faces away, or it only trimmed others (a cut extrude has one in 945 of
  1035, a Fillet in 442 of 500, a Chamfer in 333 of 367, a Combine in 175 of 190).
- **Where the chains end**: in the old component's own makers 510, in an imported body (a base
  feature no mover filled) 85, through a third component 25, in a pasted body 25, two of
  these 21.
- **Built by hand** in SolidCraft from the chain, the old component's numbers unchanged:
  volume, area, number of faces, box and centre are the stored solid's in
  - `Slider Joint Trial.f3d` mover 2232, body 1206: extrude 1170, cuts 1680 and 1796:
    11141485.2683 mm³, 958529.4488 mm², 14 faces;
  - `Leadscrew Coupler` of `RailCoreII-ZL v1.f3z` (member `ba44c8a8...`) mover 499: extrude 199,
    cuts 277 and 394: 6061.3103 mm³;
  - `Motor` of `Motor design v3.f3d` mover 1562: extrude 1390, fillet 1431: 75344.8907 mm³;
  - `Flywheel with crankshaft` of `3d-printable-radial-engine-final-f3d.f3d` mover 3718:
    extrude 3548, joins 3579 and 3620: 120452.3505 mm³. Only with the sketch's **frame**: with
    the placement it lies 10.387 mm off in z (`Connecting Rod` there, one extrude and nothing after it, differs for the
    same reason).
- **Built by the importer** from the chains of 83 files up to 20 MB (`history::brought`): 14
  components the extrude alone did not give now equal their stored solids, none was lost. Seven have an extrude as
  maker, five a revolve (`Jaw 5` of `Six Axial Cobot.f3d`: 9 extrudes and 2 revolves), two a Box or a Cylinder
  (`4-2 Sample File.f3d`).
- **Chains that need more than their features**:
  - The other piece of a Split stays beside the body, as a record the Split made: the Wallets
    (`Wallet_mm.f3d` component 6; the body of component 7 is that piece) and `Annelise.f3z`
    Split 28593 (record 28655).
  - A Combine that keeps its tool leaves the tool's body beside it: `Case_Revision 1 v49.f3d`
    mover 51898, Combine 2003 with the tool 1248.
  - The features are not all of the component the body leaves: `Case_Revision 1 v49.f3d` mover 52009, body
    12153 of component 3, whose Combine 12329 has as tool the record 3705, made and changed in
    component 3585; `Annelise.f3z` Sweep 31795 of component 28703 changes the body 26128 of
    component 15790. Whether the numbers of those are the body's component's is not looked at.
  - An extrude that cuts can itself be the maker, of the piece it cut off: `Raspberry Pi 5
    Case.f3z` mover 42665, body 30722 made by 30681, which changes 630.
- **Not a sign of membership**: the inputs of a feature's state `6CCF41D5` ("State of an
  item"). The last one is the body-changing feature of the component in front of it, of
  whichever body.
- **PasteBodies** has the same holder, selection and records, and its bodies' tags behave
  alike (the maker on the faces in 1610 of 1615), but 63 of 1661 sources are changed after
  the paste, so the old component's blob is not the pasted state; coordinates not measured.
- Open: the entries of the second form; the two u32 in front of the RemoveBody; the 22
  bodies with a face of a feature outside the chain.

#### PasteBodies

A feature `BA3059E4` (class version 1; named `CopyPasteBodies` 482, `CutPasteBodies` 198,
`Körper kopieren/einfügen` 50, `Körper ausschneiden/einfügen` 1) puts bodies of the design
into a component, as copies or taken out of where they were: 731 in 115 designs, every one in
the feature list. Samples: the smallest cut `BooleanIntersectDouble.f3d` of
`AutodeskAILab__Fusion360GalleryDataset/tools/testdata/common`, object 733; the smallest copy
design 98 of `out/fusion-extracted/9edd175c9209f8c6817a`, object 426.

- **The record** (731 of 731 read so), after the header: an empty name; a flag byte (1: u32 0
  follows); **a list (u32 n, references) of holders `2CA5A1CD`**, one for each body taken; **one
  reference to the base feature `D7015B81` that the paste makes**; 8 zero bytes; u32 k and k
  pairs of u32 (not read; k = n 276 and k = 0 198 in stream version 8, k = 0 nearly always
  before); a list of references to RemoveBody `4A782808` (a cut: one for each body; a copy:
  none); zeros, or a list of references to ReparentDecal `221EA5C3`, or entries of a joint or an
  occurrence (not read); an s16 GUID (zeros in a copy); `00 00 00`; u32 2n and references to
  the holders and their selections; `ff ff ff ff`; the name and the common end of a feature,
  the last reference being the item list of **the component pasted into**. No matrix.
  Bodies in a paste: one 656, two to eight 67, more 8 (up to 1480 and 1527).
- **The source**: a holder has one selection `9716F783`, of one body record `D26351F0` of the
  same design (4099 of 4124 holders; none 23, two 2, all in cuts). No paste names another
  design. The body is of another component in 3598, of the component itself in 501 (copies
  only); made by a base feature 3555, an extrude 262, a circular pattern 138, others 144. The
  record of a cut body says it is gone (pair `01 01`, 413 of 415), its blob still lists and
  stores it, and the paste's base feature has one body for each (165 of 165 in the 29 files
  up to 20 MB looked at): the cut body is no second solid of the design. Its RemoveBody stands in the
  component the body leaves (415 of 415) and not in the feature list.
- **The pasted body is a base feature's body.** The base feature is of the component pasted
  into, is not in the feature list and is the next entry of the timeline behind the paste (731
  of 731). It holds an own body, a timeline body and a body record for each body pasted (725;
  three pastes of two bodies in `PrintNC_Logo.f3d`, object 11292 the first, hold three own
  bodies and two records; the pastes of 70, 1480 and 1527 bodies hold 70, 395 and 644 own
  bodies and 52, 227 and 356 records). The own bodies are all in the component's `.smb` ("Base features"
  says which record). The body record's maker is this base feature, so a later Move, Combine or
  pattern names a body of a feature the feature list does not have.
- **The own body is the solid exactly as pasted; the timeline's body is as later features left
  it.** Measured on the pastes of one body (faces, edges and vertices by number, the places
  of all vertices, the planes, cones, spheres and tori):
  - no later feature names the pasted body: own and timeline body the same, in place, 54 of
    54 read. A later feature does: the same 48, moved 399, changed 126.
  - no later feature names the source: the own body has the source's stored shape in 278 of
    278 read (212 in the same place, 66 moved: all 66 between two components). A later feature
    does: 59 of 347 differ. So neither the source's blob nor the `.smbh` gives the pasted
    solid, the `.smb` does.
- **Where it stands**: in the coordinates of the component pasted into, as its timeline body
  does (the 54). Inferred: the 66 moved ones differ from their source by the two components'
  placements when pasted; the motion was not compared with the occurrences' matrices.
- Samples: stream version 3 design 28 of `out/fusion-extracted/641992bb91ff0366c027`, object
  222; version 8 design 5 of `335772af2ca7f4a37da4`, 928; four bodies copied
  design 3 of `968bf7af111cbf3b6328`, 7193; five cut `DIY_Electronics_Cabinet_v68.f3d`, 144316;
  with ReparentDecal design 11 of `b1f4d467219eea4c29d4`, 296959; with a joint's entries design
  13 of `edf9aa4b088a5212c9fc`, 2016; a paste and a Move of it `PrintNC V4 Metalcutter
  V4.0.39-B1.f3d`, 4282310 and 4282348.
- Open: the u32 pairs; the entries of a joint or an occurrence; the 23 holders without a body
  record (the base feature still holds bodies); the six pastes whose numbers differ.

#### Move

A feature `64E40C8E` (class version 0 in every design; named `Move`, `Verschieben` in 42)
moves bodies by a rigid motion: 2525 in 252 designs of 141 files, 2275 in a feature list
and 250 in a timeline only. Sample: `liangy10__APP2/single chanel puller (rubber
band).f3d`, Move 1844 at place 23 of the timeline.

- **The record**, after the header: a reference to its **transform object `84E6245F`**;
  u32 1; a reference to its **holder `2CA5A1CD`**; an s16 GUID (zeros); `00 00 00`; a u32
  count and the references to its parts (the holder, a selection, the transform; with
  other kinds a point `69EE2FA7`, a selection `5662F619`, a plane `F2A7590D`, placements
  `7B6C3C2D`, `5A1BF548`, `74CA4562`, parameter items `D91D429C`); a u32 (7 and 0x39 seen,
  not understood); the name and the common end of a feature; the last reference is the
  item list of its component.
- **The holder names what is moved**: `00 00`, a u32 count and that many references to
  selections `9716F783`, then a `2DF7DA30`. A selection (class version 1) holds a recipe
  `7ACC2A03`, two s16 GUIDs and, for a body, count 1 and its **body record `D26351F0`**
  ("Combine"). One selection in 2337 Moves, two in 103, three in 13, four in 15, five in
  10, up to 810.
- **The transform object** (class version 2; 3 in some files of stream version 8): the
  header; zeros, or with kind 2 references to a `2E3AC990`, two placements `7B6C3C2D`
  and a `2E3AC990` between zero bytes; **u32 the kind; a byte: 0 and the motion follows,
  1 and none does; the motion, 16 f64, a 4×4 matrix by rows with the translation in the
  fourth column, in cm**; `00 00 01 00 00 00 00`; a reference to the Move; then the
  kind's parameter items, a state and references to the Move and the item list. The
  matrix ends 7 bytes in front of the transform's first reference to the Move in all
  2525 (in a stream whose references carry the class, in front of `01` and the id).
- **The kinds**, each matrix a rotation with a translation (3×3 orthonormal within 1e-9,
  determinant +1, last row 0 0 0 1; 2504 of 2504 that hold one):
  - 0, by distances along X, Y, Z (three parameter items `D91D429C`): 47;
    `Teaching+Wall+IND (1).f3z` object 6012.
  - 1, a rotation by an angle about an axis (one parameter item and a plane/axis
    `F2A7590D`): 96; `EnderWire-Open-Initial.f3z` object 1154.
  - 2, point to point (placements): 760, and 8 without a matrix; `Spur Gear -
    Challenge.f3d` object 215; without: `CENTERSTAGE_Off_Season_Fusion360.f3z` object
    17097.
  - 5, a free move (no parameter): 1601, and 13 without a matrix;
    `Roof+Mounted+Solar+Panel+Array+IND.f3d` object 8470; without: `CNC-Router v34.f3z`
    object 7441.
  The matrix is the whole motion for every kind: a kind's parameters and points are how
  the user gave it. Kind 4 is an Align's (below).
- **Without a matrix the motion is the identity**: the byte is an "is the identity" mark. In the
  681 zip files up to 60 MB no written matrix is exactly the identity, none of 2118 transform
  objects and none of 15746 placements `7B6C3C2D`, which hold the same byte in front of theirs;
  20 and 2135 have the byte 1 and no matrix. Built with nothing moved, SolidCraft gives exactly
  the stored solids of `midspan_panel_clip_3mm_x12 v16` (two Aligns without one, below).
- **What the selections name** (by kind, listed or not): body records only in 2478 of
  the 2525 (kind 5 listed 1430, unlisted 146; kind 2 listed 665, unlisted 96; kind 1
  listed 96; kind 0 listed 44, unlisted 1). The others name objects that are no body
  record: with a `2C54F6D6` 13 (one with `8EE00B00`), `C6EE7300` 8, parameter items 6,
  `74CA4562` 3, a selection without a record 6 (`itsebuka__3-DOF-Robotic-Arm/Iteration
  1.f3z` object 128278, `helicopter-gearbox/MGB_3.f3z` object 4976), no selection 1
  (`Teaching+Wall+IND (1).f3z` object 6425), single ones with `60403D47`, `40DCC3F4`,
  `12D00AC0`, `702B9CD2`, `8C188F11`, `AC202226`, `E55D0457`, and sketch objects
  `DCA267ED`, `C2CEDAE7`, `362B7EC3` (`ESP32 Time Server enclosure.f3z` object 68932).
  Some of these are no references: the scan that counted them read the id of a selection whose
  lowest byte is 1 as one ("References"). So in Move15 4093 of `multi_channel_assembled_v3.f3z`
  (4097, to the `AC202226` 16), Move34 65525 (65537, to the `702B9CD2` 256) and Move4 61949 (61953,
  to the `12D00AC0` 242) of `2602e-worlds-robot.f3z`, Move1 18429 of `Left Finger BioMech
  Prosthesis V2 beta.f3d` (18433, to the `C6EE7300` 72) and Move13 65629 of `ESP32 Time Server
  enclosure.f3z`: all five name whole bodies. The others of the list were not counted again.
- **A MoveBody `74479086` (class version 1) is a free Move under a class of its own**: 33 in one
  file, `Reciprocating Motion.f3d` (object 5327), each behind a base feature and naming its one
  body. The record is the Move's, with a GUID where the Move's is zeros (the same in the two
  compared: `c7816482-7ed9-49da-a3e9-ff1a8fdbf8f6`); the u32 in front of the name is 0x6d and
  0x40 in those. The transform is of kind 5 in all 33, its matrix always there: translations of
  up to 4 mm. Built so, SolidCraft gives exactly the stored solid of 20 of the 23 components with
  a body; of the other three it does not model two base bodies and leaves faces of the third out.
- **The matrix moves the body in its component's coordinates, proved by built
  histories**: with the bodies moved by it about the component's origin, SolidCraft
  builds exactly the stored solids of `Magum23__DTS-diy-wheel-truing-stand/wheel_aligment_arm_right_20mm_offset.f3d`
  (three Moves of the body of record 589: a half turn about Y with a translation
  (−2, 0, −5) cm, kind 1; then two translations), of the component `Top_Half` of
  `doudar__SmartSpin2k`, `Shifter_Cover v6.f3d` (a translation by 0.15 cm in z) and of
  `High Flow Water Pump v27` of the six `Powersports Water Pump Assembly.f3d` (−0.254 cm
  in z). The Moves stand between other features, and those behind them act on the moved
  body.
- **A Move that the stored body does not show**: `CAM_3-axis_PWP-Base/Challenge/Powersports
  Water Pump Assembly.f3d` (and the one of `PWP-Housing/Challenge`), component `High Flow
  Water Pump v21`: sketch, symmetric extrude (record 282), Move 22200 by −0.254 cm in z,
  the same three as in `v27` above; but the stored body is the extrude's where it was
  made (z −12.7 to 12.7 mm, not −15.24 to 10.16). Its flags are `01 01`: it is rolled back
  ("Suppressed and rolled back").
- **No Move of the corpus makes a body**: no body record names a Move as its maker (0 of
  2525). A moved body keeps its record and its maker (the sample: record 1080, body
  1075, made by Extrude 1043; the matrix is a translation by (3.7, 0, −2.1) cm). A flag
  for a copy was not found.
- **A Move of a base feature's body** names the record of the timeline's body ("Base
  features"). No built history confirms one: of the components of 122 files where a Move
  is the only kind in the way, SolidCraft refuses the base feature's own body in 21
  ("needs repair") and one differs in place only (`Dold18__vex-2602e-high-stakes`,
  `2602e-worlds-robot.f3z`, component `Alu C Half Thick 1x3x1x23 (1)`: whether the own
  body in the `.smb` is stored where the Move left it was not looked at).
- Open: the u32 in front of the name; the selections of other classes; a copy; whether an
  unlisted Move beside listed features moves a body of its component ("Features the
  feature list leaves out").

#### Align

A feature `359F7902` (class version 0; named `Align`) moves bodies so that a point, an edge or a
face of theirs lies on another: 62 in the 28 components that list one.

- **The record is a Move's**, its transform object too, with **kind 4**: the motion written in 55,
  none (the bodies stay) in 7. Sample: `midspan_panel_clip_3mm_x12.f3d`, component `… v16`, Aligns
  1534 and 1578 without one, 1653 and 1716 with a shift.
- **Its first holder `2CA5A1CD` names the bodies**, as a Move's does (selections `9716F783`).
  The holders and points behind it (`69EE2FA7`, `7B6C3C2D`, `5662F619`, `5A1BF548`, `F2A7590D`) are
  what was laid on what; the motion is their result and needs none of them.
- **Confirmed**: SolidCraft builds exactly the stored solids of `Hex Nut (Piston, 6-40, Steel)`,
  `sturdy_handles 8.5mm` `Print`, `Shifter_Cover v9` `Top_Half`, `z_mount_rear`
  `Z_Alignment_Tool_Rear` and the panel clip.
- Open: which point, axis and flip each part stands for (needed only to keep an Align editable).

#### Scale

A feature `D45FD6C4` (named `Scale`, in the program's language: `Ölçek`) makes bodies larger or
smaller about a point: 98 objects in 39 files. Class version 3, behind the header:

    u8 0; u8 flag, when 1 a text (u32 length, always 0)
    f64 factor (the uniform one; 0, 1 or another number when it is not uniform)
    ref 69EE2FA7 (the point that stays); ref D91D429C (the uniform factor) or null
    u32 1; u8 0; u8 uniform (1) or not (0)
    three refs D91D429C (X, Y, Z), null when uniform
    u32 1; ref 2CA5A1CD (the bodies)
    s16 GUID (zeros or real); u32 0; u32 count and refs to its parts; u32; name; the common end

- The parameters have the roles `ScaleX`, `ScaleY`, `ScaleZ` and no unit; the uniform one has the
  role `ScaleX`. The holder names whole bodies (selections `9716F783`), as a Move's does.
- **The point `69EE2FA7`** is a hole's ("Hole"), with kinds of its own:
  - 1 (nearly all): in the coordinates of the Scale's component.
  - 10, a sketch's point (its selection is a `5A1BF548`): the four Scales 48215, 48242, 48269 and
    48296 of `MGB_3.f3z`, all about one point. The coordinates are not the component's: component
    `planet dişli 1 v1` is stored about (0, 10.0805, −40.5835) mm (its body before and after the
    factor 0.1), and the point says (0, 10, 0.1038). The sketch is one of another component. Open: the
    conversion (the first three name two occurrences, `2E3AC990`; the fourth none).
  - 22 (refers to a `22975A91`): `BiomechanicalLegProsthesis` 20658. Not looked at.
- **Another record**: `2602e-worlds-robot.f3z` 59776 has a `5A1BF548` where the holder is; it
  scales something other than bodies.
- **Confirmed**, SolidCraft builds exactly the stored solids: `Knob_Cup`, `insert2` and `insert3` of
  `Case_Revision 1` (v19, v48; one factor for each direction), five components of
  `entire assembly v5.f3z` (one factor for all).

#### MoveFace

A feature `21B67709` (class version 0; named `MoveFace`) moves picked faces of a body by a
rigid motion and extends their neighbours to meet them. 397 in 96 designs; the 234 of 35
files read below.

- **The record is a Move's** ("Move"), field for field: the reference to its **transform
  object `84E6245F`** (class version 2 in all 234), the **holder `2CA5A1CD`**, the parts, the
  name and the common end. The matrix stands where a Move has it, in cm, and its kinds are the
  same: 5, a free move, 230; 0, by the distances along X, Y and Z (three parameter items), 3
  (`umbilical_mount_front.f3d` object 7075, `ba_drive_units.f3d` 311955).
- **Holders in the holder**: it can list further holders `2CA5A1CD` in place of the selections,
  each with one selection, and the feature lists those among its parts too
  (`z_carriage_rear.f3d` 118537: 8, `M3x8 SHCS (1)` built from them is exactly the stored
  solid; `MPX_Electronics_Cabinet_v29.f3d` 143915: 40). Some of them hold two references to a
  `2E3AC990` behind the list: meaning not known.
- **Without a matrix** (the byte 1 in its place, as in a Move): `PrintNC-V3.0.f3d` 2063036 and
  1172046, kind 0 with all three distances zero. Nothing moves.
- **The holder names the faces** as an OffsetFaces' does: selections `5662F619`, a recipe
  each and the body's record. 1 to 245 faces. The copy kept of each face is the face before it
  moved; found for all faces of 226, for none of 7.
- **The motion is a plain shift in 223**, a turn in 10 (20 degrees in 4 of them:
  `PrintNC_Logo.f3d`). Many of the listed faces do not change by it: a plane shifted in
  itself, a cylinder shifted along its axis.
- **What the shift changes**, by features: one plane 62, two planes 33, one cylinder (a hole
  moved sideways) 22, **a plane and a cone 21**, four planes and more 21, sets of holes,
  cones and planes the rest. The plane and the cone are the end of a screw and its chamfer,
  moved along the screw's axis: the screw made shorter (`front_idler.f3d` 31447, `M3x40 SHCS`
  by 10 mm; `z_mounts_front.f3d` 58430, by 4 mm) or longer (`PrintNC V4 Metalcutter
  V4.0.39-B4.f3d` 3047069, by 8 mm). `M3x40 SHCS` and `M3x16 SHCS`, built so, are exactly
  the stored solids. The chamfer is one of 45 degrees, or of 55 (`M3x8 SHCS` of
  `ba_drive_units.f3d`, 4 mm shorter).

#### OffsetFaces

A feature `D087EFE5` (class version 0; named `OffsetFaces`, `Flächen versetzen` in 152,
`CarasDesfase` in 3) moves picked faces along their normals: 1198 in 222 designs (stream
versions 8: 538, 5: 291, 4: 240, 3: 129), 1173 in a feature list, 25 in a timeline only.

- **The record**, all 1198 read so to the end: the header; `00 00` (656) or `00 01` and a
  u32 0; a reference to its **distance, a parameter item `D91D429C`**; u32 1; a reference to
  its **holder `2CA5A1CD`**; an s16 GUID (zeros in 1156); `00 00 00`; a u32 count and the
  references to its parts (exactly the holder, its selections and the item); a u32 (not
  understood); the name and the common end of a feature, whose last reference is the item
  list. No option stands in it: nothing for tangent faces, nothing for a kind of offset.
- **The holder names the faces**: `00 00`, a u32 count and the references to selections
  `5662F619` (class version 2 in 980 features, 3 in 174, 1 in 44), one for each face: one in
  908, two in 106, four in 78, up to 310. A selection holds a recipe `7ACC2A03`
  `bounded_face_recipe_data`, a copy `C46D3EEB` and the body record `D26351F0`; the recipe's
  first entry is the tags of the picked face ("The face a selection names"), the others its
  surroundings. 3023 selections: 2 without a recipe; 1811 on a body an extrude made, 710 a
  base feature, 327 a Split.
- **The distance**: the item's role is `distance`, its value in cm like every length (unit mm
  in 1152, in in 46); negative in 671, positive in 524, zero in 3 (`PrintNC-V3.0.f3d`, 2040883).
- **Positive is along the face's outward normal** (material is added), negative inwards: a
  bore with a positive distance gets smaller. Proved by geometry: the `.smb` keeps the picked
  face as a body of that one face under the tags of the recipe, as it was before; the
  `.smbh` holds the moved face under the same tags, often with ids appended. In 2134 of
  3023 selections the two surfaces lie apart by exactly the distance with its sign (1e-6 cm).
  The only two that lie apart by the opposite were moved twice (next but one point). Mostly
  planes and cylinders, also 17 cones, 10 tori and 5 spheres; the cylinder's radius changes by
  the distance, its axis stays.
- **What the neighbours do**: they stay in their own surfaces and are extended or trimmed. A
  cylinder tangent to the moved plane that was not picked (a fillet) stays tangent and keeps
  its radius (97 pairs of 12 designs, e.g. design 15 of `out/fusion-extracted/b5492214701c95e8efee`,
  1216), so it moves along (another radius only in 9 pairs of one design, `vz200.f3d`, 86637);
  one that was picked too changes its radius (331 pairs of 17 designs, `bike mount v4.f3d`, 5705).
  Faces that vanish or that the move makes: not looked at.
- **A later OffsetFaces can pick the moved face under its longer tags**; then the distances
  add up: design 155 of `fc149a5a7d76ad524c1d`, 48698 moves a face by 0.1 (the `.smb` keeps it
  there under the tags with an id appended), 56539 picks that one, -0.2, and the final face lies at
  -0.1. Such sums give the final place in 52 of the 181 measured selections that do not lie at
  their own distance.
- **Not proved**: in 365 selections no face of the final solid has the tags (later features took
  or renamed it), 288 are of surfaces not measured, 49 have no copy to compare, and 129 lie
  elsewhere without an explanation: 36 in `vz200.f3d` (79264), 18 in design 2 of `42336f7c5741ecc1cb26`
  (21447), 16 in `PrintNC-V3.0.f3d` (11115), 10 in design 4 of `3ea40d57a417437a7a7d`
  (6 more, whose copy is a larger body, were not looked at); also design 73 of
  `fc149a5a7d76ad524c1d`, 19764 (0.55, not moved) and `Orbiter Toolhead Sensor Mount v3.f3d`,
  10418 (a sphere).
- **Picked faces** with one surface found: plane 1512, cylinder 1144, spline 197, cone 24,
  torus 10, sphere 6; none or several in 130.
- **Two faces can have the same tags** (one face cut in two): then the feature has two
  selections with equal recipes and the `.smb` two copies, at different places
  (`Case_Revision 1 v19.f3d`, 112834). Which copy belongs to which selection does not matter
  as both move.
- **A face can have more copies alone than the feature has selections of it**: the `.smb`
  keeps bodies of one face under the same tags for other features too, and at other times: mostly
  in one surface with different outlines, in some every edge of one an edge of the other
  (a plane with 4 and with 6 edges, `Alu_Mount_Adapter.f3d`, tags `5:[1296]`); the case tops of
  `ESP32_TouchDown_Case.f3z` and `..._with_Grid.f3z` keep under `2:[310]` the whole face before
  the Shell and the rim it leaves.
- **Which copy is the picked face** the number at the head of the selection's copy
  `C46D3EEB` tells, through the list `E55D0457` ("A face picked for a fillet or a chamfer"): the
  same rule for OffsetFaces and Shell. Evidence, all files up to 20 MB with one of the two
  (505 OffsetFaces with 993 selections in 81 files, 75 Shells with 108 in 47):
  - 1099 of the 1101 selections have one copy and its number leads to a tagged face record. No
    tag is used to get there, and 1067 of the faces have exactly the tags of the recipe's first
    entry (all 108 of the Shells); 1065 stand alone by their edges; `Orbiter
    Toolhead Sensor Mount v3.f3d` 688 is a whole sphere of radius 3.5 mm, a face with no edge
    at all, 10418 of that file a sphere too (its copy not looked at). In 923 of them the tags find that one face too, in 142
    (123 and 19) they find several.
  - **Selections of one feature with the same tags lead to different faces, each once**: in all
    31 groups of 18 files, 27 of them with as many copies as selections (`Device Stand.f3d` 16063:
    three selections, records 6, 4, 2).
  - `oat_guide_scope.f3z` 49487 has under one name three cylinders about y and one about z: its
    three selections lead to the three about y.
  - 21 faces share a tag with the entry and have others, so the tags alone found none
    (`Case_Revision 1 v14.f3d` to `v52`, 2041 and 2057; `macro keyboard v2.f3z` 93992).
  - 11 have tags of the same text and other ids, one more or fewer (`vz200.f3d` 115605:
    `2:[1001, -1021]` picked, `2:[1001, -1021, -1025]` kept) or several others
    (`ba_drive_units.f3d` 364010): by the look the same face under the name of another time; not
    proved. The picks of an OffsetFaces with such a copy in the whole corpus are in 8 components, one
    feature each: the pick has an id more in `Casing.f3z` and `all together.f3z` 364609 (-721),
    `Rover_Full.f3d` 17014 (-546) and `EnderWire-Open-Initial.f3z` 414530 (-15113), the copy
    in `Direct Mount Mod v12.f3z` 138720 (-556) and `PrintNC-V3.0.f3d` 846630 (-8982); also
    `Prusawire.2026.R1_Modeled_Belts.f3z` 95979.
  - 2 selections have no copy (`3-8 Sample File.f3d` 13243, 13257).
- **Outlines of the picked cylinders** in those files (the copies alone, 222): two full
  circles about the axis 135; two arcs about the axis and two lines along it 63; the other
  24 hold more arcs and lines (a band with notches), ellipses that are no circles about the
  axis (cut at a slant) or splines.
- **A chamfer beside a moved face that was not picked moves along**, as a tangent fillet does:
  the bore of radius 49 mm of `TechCNC_AP4060_25052026.f3d`, `A64P корпус подсветки`
  (`OffsetFaces1`, one selection, -0.1 mm) has a chamfer cone of 45 degrees at its rim. After
  the feature the `.smbh` holds the bore with radius 48.9 and the cone with its tip 0.1 mm
  farther along the axis, so the chamfer keeps its width and the plane beside it gets smaller.
- **A face can vanish**: a fillet of radius 2 mm picked and moved by 2 mm onto its own spine
  (`Robotito v3.f3z`, `WheelRight`, `CarasDesfase1`); the feature gave a solid all the same.
- Samples: a plane, stream version 5 design 12 of `a1509ac8f21d558b353d`, 331 (-0.28 mm);
  version 8 design 96 of `4493bbb4944cdf004a2a`, 374 (+0.1 mm); version 3 design 51 of
  `a26a26d5165a618d0db8`, 548; an outer cylinder, design 4 of `09a07846423dc09621de`, 242
  (-1 mm, radius 10 to 9 mm).
- Open: the u32 in front of the name; `00 01`; the GUID of 42 records; a byte 1 in the seven
  bytes behind the names of 4 (`946b88961450785ccaed`, design 6, 6313).

#### BoundaryFill

`49004167`, class version 2, only in the two Bottle files: 14187 in both (step 7.1) and 16784 in
`Bottle Sample - Small.f3d`. Not read by the importer: SolidCraft refuses it on the file's own body
(REFUSALS.md). In the record, 394 bytes each: from byte 19 `00 01`, five zero bytes, `04`; then after a
u32 1 each, references to two holders `2CA5A1CD`, **the tools**: one with a body selection `9716F783`,
one with the selection `5A1BF548` of a work plane; an extent `5AC5B5CD`; `233D4E1B`, which names
both holders and their recipes `7ACC2A03` (most likely the picked cell); the body record `D26351F0` of the
new body. The result of 14187 is the cavity of the shelled bottle below the plane at z 70 mm, a new body
beside it: 2384804.989 mm³, 17 faces, z -141.813 to 70. Which bytes say the operation and
whether the tools are kept is not looked at.

#### Shell

A feature `E8063467` (class versions 2 and 3): 133 in 80 designs, all in a feature list.

- **The record**, all 133 read so: the header; `00 00` or `00 01` and a u32 0; **a u8, the
  tangent chain by the look** (1 in all but five designs: Concept Car, Form Car Body, Bottle
  Sample, Bottle Sample - Small, `DecorativeVase.f3d`); in version 3 one more u8, always 0;
  two references or nulls to parameter items `D91D429C`, **the thickness inside** (role
  `innerThickness`) and **outside** (role `outerThickness`); two or three empty lists (u32 0);
  a u32 1 and a reference to its **holder `2CA5A1CD`**; an s16 GUID (zeros); `00 00 00`; the
  list of its parts; the common end of a feature.
- **The side** is which of the two items is there; no flag repeats it. Inside alone in most;
  outside alone in 9 files (`Box.f3d`, `Spoon`, `VacuumCleanerNozzle`, `sEMG_sensorCasing.f3d`,
  `BiomecanichalLegProsthesisPrototype.f3d`, `ArduinoUnoEnclosure.f3z`, `Monitor_5-Zoll.f3d` 4743,
  the two `ESP32_TouchDown_Case` 872); both only in `Halo Controller v137.f3d`: 6344 (0.93 and
  1 mm) and 6361 (1 and 1 mm). Values are in cm; the expression may name a user parameter.
- **The holder names faces or bodies.** Faces: one selection `5662F619` for each removed face
  (1 to 13), its recipe `bounded_face_recipe_data`, whose first entry is the face's tags, and
  the body record of its body ("The face a selection names"); which copy of it is meant as for
  an OffsetFaces ("Which copy is the picked face"). Bodies: selections `9716F783`,
  and no face is opened, a closed hollow (17 Shells, `Device Stand` 1019, `Vase` 773).
- **Several bodies in one Shell**: `Prusawire` 5641 (three faces of three bodies),
  `Monitor_5-Zoll.f3d` 1322 (two bodies).
- **Proved by the solids** ("Shell" in MAPPING.md): inside and outside, one and two faces, the
  thickness. `Security+Camera+IND (1).f3d`, `Top Cover`: 2.5 mm inside; the stored solid has the
  cylinders of 75 and 72.5 mm and the tori of 63.36 and 60.86 mm.
- **A wall that is as thick as a later Shell stays.** `square_triple_2mm_ v2.f3d`: three posts,
  each extruded on one plate and hollowed by a Shell of 1 mm; the stored solid keeps the 1 mm
  walls of the earlier ones (rings of 84, 60 and 36 mm2 beside a post of 16).
- **Not proved**: the chain's byte. In the six files whose Shells SolidCraft
  builds, the other value gives the same bodies: no picked face there has a smooth neighbour. A lead: the
  five designs with 0, once their other features are read.
- **Open**: version 3's second u8; what the empty lists hold; both sides with other values.
- The Shells of the two Bottle files (14109 in both, 2 mm inside, no chain) open 8 faces of a Form body
  (2814043.146 mm³ before, 236579.520 after, 88 faces). Its rim is bordered by 8 bicubic spline patches,
  10 by 10 poles, each with a corner where the two parameter directions run against each other
  (cosine -1): (0, -34.21, 151.91), (±16.52, -27.32, 151.89), (±23.94, -9.05, 151.87), (±16.17,
  8.87, 151.84), (0, 15.43, 151.8).
- Smallest: `glass bottle v1.f3d` 663 (2 mm, face `3:[302]`). The copy of that face has its
  circle at z = 240.0000035762787 mm and its plane at 240.

#### Thicken

A feature `BCE0AD0E` (base `2EDC2536`, module Fusion; its name text is `Thicken`, `Verdicken`
in a German file): a surface body, or faces of one, given a thickness and so made a solid.
25 objects in 16 designs of 16 files, all in a feature list; without the copies of a design
19 in 13. Class version 0 in the streams 3, 4 and 5 (14 objects: 720 bytes in stream 3, 320
to 325 in the others), version 1 in stream 8 (11 objects: 331 to 401 bytes).

- **The record**, all 25 read so (from offset 19): `00`; a u8 and, when it is 1, a u32 number
  of named values (0 in all; the u8 is 0 in `7-5 Example File.f3d` 5408 and `TheHelmet.f3z`
  1279); **in version 1 one more u8**, always 0; a u32, **the operation** (4 a new body: 22;
  1 a join: 3; no other value occurs); a u32 count and references to its **holders
  `2CA5A1CD`** (one in 24, two in the Vase); **a u8, both sides** (1 in three, see below); a
  u8, 1 in all 25 (not explained); a reference to the parameter item `D91D429C` of **the
  thickness** (role `Thickness`); lists of bodies, each a u32 count and references (three in
  version 0, four in version 1, whose first is empty); an s16 GUID (zeros); `00 00 00`; the
  list of its parts (3 in `7-5`: the holder, its selection, the item; 6 in the Vase); a u32
  (0x29f in `7-5`, 0x21 Vase, 0x65 Turbine, 0x0b `Design 16`: not explained); the name
  (`Thicken`), a u64 number, the user's name (empty) and the common end of a feature.
- **The lists of bodies** are the ones of an extrude ("The bodies an extrude or a revolve
  acts on"). A new body: the list of bodies made holds one body record `D26351F0` whose
  maker is the Thicken, the others are empty. A join: the lists of bodies made and used are
  empty and the last holds one holder `2CA5A1CD` with one selection `9716F783` of the body
  joined (`Casing.f3z` 364784: the body Thicken 364693 made; `Prusawire` 1713: the body of
  an extrude).
- **What is thickened** is what the holders list: selections `5662F619` of faces (lead u32
  `00000001`, recipe `bounded_face_recipe_data`, a copy `C46D3EEB`) or `9716F783` of a body
  (lead `00000100`, recipe `body_recipe_data`), each with the body record of its body. In
  every file all of them name one surface body:

  | Picked | Thickens | The surface body is made by |
  |---|---|---|
  | one face | `Turbine.f3d` 390 | an extrude of single sketch curves (347) |
  | | `Micro Class Drone.f3d` 65903, 68053, 70191, 72448 (four components) | a Form |
  | | `Design 16 v1.f3d` 722 | a Loft (531) |
  | | `7-5 Example File.f3d`, `7-6 Example File.f3d`, `7-7 End File.f3d`, `7-7 Example File.f3d` 5408 (one Thicken, four files) | a Form (4083) |
  | | `FlangeCutter.f3z` 173037 (component `Stub`) | an extrude (172817) |
  | | `Casing.f3z` and `all together.f3z` 364693, 364784, 365279 (one design, two files) | a SurfaceOffset `1589BC73` each |
  | five faces | `Prusawire.2026.R1_Modeled_Belts.f3z` 1713 (`M3 hex nut T-Nut 3030 v3`) | an extrude (806); the body has these five faces |
  | two faces in one holder, the body in a second (lead `00000200`) | `DecorativeVase.f3d` 9005 (`PracticeSession1`) | a SurfaceStitch `16722593`; the body has these two faces |
  | the body | `Motorcycle Suspension Linkage.f3d` 12008 (three files) | a SurfaceOffset (9060) |
  | | `TheHelmet.f3z` 1279 (stream 3) | a Revolve (1010) |
  | | `Casing.f3z` and `all together.f3z` 365452 | a SurfaceOffset |

  Where the stored solids were looked at (below) the faces picked are all the faces of
  their body; a Thicken of some faces of a body was not found.
- **The thickness** is the item's value in cm with its sign: +1 mm (Turbine), -0.2 mm (the
  Drone's four), 0.5 cm (`Design 16`), -5 mm (`7-5`), 1.2 mm (Vase), -2 mm (Helmet), -0.14 in
  (FlangeCutter), -0.125 in (Motorcycle), -1, -2, -1 and -2 mm (Casing), -1 mm (Prusawire).
  **The sign is the side**, counted along the face's outward normal as the stored surface
  body has it (the sense the STEP writer gives its faces): proved by the solids below, each
  with the sign of the file, the other sign giving the body on the other side. The normal is
  not told by the feature that made the surface: of `Turbine.f3d` 347, a spline extruded along
  its sketch's normal, it is against the curve's direction × that normal.
- **Both sides** (the u8 in front of the item) is 1 in `Design 16 v1.f3d` 722 (0.5 cm),
  `Casing.f3z` 364784 (-2 mm, the join) and 365452 (-2 mm). The body is then the thickness
  to each side: `Design 16`'s has the box of its surface and 167170.636 mm³ = its surface's
  16737.203 mm² × 9.988 mm; 365452's 868.192 mm³ = 217.089 mm² × 3.999 mm.
- **Checked by the solids.** The bodies the file keeps after each step
  (`--history-steps`, with the shared reader let through for open bodies: WORKING-NOTES
  "Fusion: a feature on a surface body") give the surface body in front of the Thicken and
  the solid behind it. SolidCraft 0.68.0's `surface.thicken` of that surface body alone,
  with the thickness and sign of the file, against the file's solid:

  | Thicken | Surface | The file's body | SolidCraft's |
  |---|---|---|---|
  | `7-5 Example File.f3d` 5408, -5 mm | a Form's, 1 face, 8945.82 mm² | 43051.598 mm³, 19337.148 mm², 6 faces (`tolerance_mm` 0.01935) | 42997.113 mm³ (-0.127 %), 19337.582 mm² (+0.0022 %), the same box, 6 faces |
  | `Turbine.f3d` 390, +1 mm | an extruded spline, 1 face, 9924.014 mm² | 9912.511 mm³, 20235.539 mm², 6 faces | 9917.786 mm³ (+0.053 %), +0.0021 % area, the same box |
  | `Motorcycle Suspension Linkage.f3d` 12008, -3.175 mm, the body | 3 faces, 275.500 mm² | 866.786981 mm³, 1009.206317 mm², 16 faces | 866.786795 mm³ (-0.00002 %), +0.00023 % area, the same box, 16 faces |
  | `Prusawire` 1713, -1 mm, a join | 5 faces | the joined body 763.927573 mm³, 681.965 mm², 37 faces | 763.929408 mm³ (+0.00024 %), +0.00083 % area, the same box, 37 faces |
  | `Casing.f3z` 364693, -1 mm | an offset spline face, 1212.830 mm² | 1217.391 mm³, 2886.343 mm², 10 faces | 1216.284 mm³ (-0.091 %), +0.077 % area, the same box, 10 faces |
  | `Design 16 v1.f3d` 722, 0.5 cm to both sides | a Loft's, 1 face, 16737.203 mm² | 167170.636 mm³, 40065.974 mm², 6 faces | `symmetric` fails (5 and 10 mm: `ApproximateSurface ... above the tolerance 2.5e-6`); +5 mm as a new body, then -5 mm joined: 167242.700 mm³ (+0.043 %), +0.020 % area, the same box, 8 faces. Of SolidCraft's own loft `symmetric` with 10 mm builds: 167230.003 mm³ (+0.036 %), +0.013 % area, 6 faces |
  | `Casing.f3z` 365452, -2 mm to both sides, the body | 1 face, 217.089 mm² | 868.192 mm³, 6 faces | `symmetric` fails the same way; +2 mm, then -2 mm joined: 868.339 mm³ (+0.017 %), +0.31 % area, the box within 0.001 mm, 10 faces |
  | `DecorativeVase.f3d` 9005, +1.2 mm | a stitched body, 2 faces, 21457.180 mm² | 25065.823 mm³, 5 faces | fails to either side: the wall is thicker than the face curves (it names 0.6 and 0.28 mm as the most) |
  | `FlangeCutter.f3z` 173037, -3.556 mm | 1 face, 49634.752 mm² | 172971.156 mm³, 6 faces | fails to either side: "SMLib's result is not a closed solid" |

  So the side and the thickness are read rightly in all seven that build, and none of the
  seven is the file's solid exactly: where the surface is a spline the offset face is an
  approximation in both programs (Fusion's own body of `7-5` has a tolerance of 0.019 mm),
  and only the planar and cylindrical ones (Motorcycle, Prusawire) agree to 2e-7 and 2e-6
  of the volume. `7-5` and `7-6` give the same numbers with the surface taken from the
  Form's kept record ("Form") and not from the step in front: it is the same body. Not
  measured: `TheHelmet.f3z` 1279, the Drone's four, `Casing.f3z` 364784
  (both sides and a join) and 365279.
- **Open**: the u8 behind "both sides" (1 in all); version 1's u8; the u32 in front of the
  name; why the first u8 is 0 in two; the 720 bytes of the Helmet's record in stream 3 (read
  by the same fields; its holder has 393 bytes and its selection 618); a cut or an intersect
  (operation 2 and 3: no file has one); faces that are not the whole body; a Thicken of a
  solid's face (none: every one names a surface body).
- **Ruled out**: a direction field (the side is the sign of the thickness); a second
  thickness for the other side (both sides have one item, counted once to each side); a
  flag that tells faces from a body (the holder's selections do, by their class).
- Smallest: `7-5 Example File.f3d` 5408 (320 bytes; the Thicken is the one thing its
  history waits for, as in `7-6 Example File.f3d`). A join: `Casing.f3z` 364784. Both
  sides: `Design 16 v1.f3d` 722 (220 KB).

#### Patch

A feature `BF77AE1A` (name text `SurfacePatch`, `Flächenbearbeitung` in a German file): a closed
outline filled with a surface, always a surface body of its own. 22 objects in 9 files, 20
without the two both `7-7` files share. Class version 5 in stream 4, 6 in the streams 5 and 8.

- **The record**, all 22 read so (from offset 19): `00`; a u8 and, when it is 1, a u32 number
  of named values (0 in all); 6 zero bytes; a u32, **the operation** (4, a new body, in all);
  a u32 count of **outlines**, each a u32 count and references to edge entries `7A1DDA31`; a
  u32 count and references to the **regions** (holders `2CA5A1CD`, each with a sketch region
  `4BD53E5A`); a u32 0; *in version 6 one more u32 0*; a u32 count and references to the
  holders of **what lies inside** (curves and points the surface runs through); a u32 0; *in
  version 6 one more*; a reference to `E17B013D`; *in version 6 a u32 0*; a u32 count and
  references to the body records `D26351F0` **made** (one for each region or outline); 8 zero
  bytes; an s16 GUID (zeros); the list of its parts; a u32 number of its place; the name text
  and the common end of a feature. The user's name is there when given (`Spacer Top Patch`).
- **An entry `7A1DDA31`** (version 0): `00 00`; a u8 F, 0 or 1; a u32, **the continuity** to the
  face beside the edge; a u32, 2 or 0; an f64 -1; a reference to a holder `2CA5A1CD`, which has
  one edge `5662F619`, one sketch curve (`5A1BF548` with `E2CEFD18`) or, inside, a sketch point
  (`D95DBAC0`).
- **The continuity** is 0 in all but one Patch, `7-7` 12659, which has 1: tangent. SolidCraft's patch
  of that outline with `g1`, stitched as in the file, is the stored solid ("Stitch"); with
  `g0` it is so too, so the files support the reading and do not prove it. 2 (the dialog's
  curvature) was not seen.
- **The forms**:

  | Outline | Patches |
  |---|---|
  | regions of a planar sketch | `Monitor_5-Zoll.f3d` 2028, 3084, 16008, 19975 |
  | one run of straight edges | `Monitor_5-Zoll.f3d` 16863, 16981, 17060, 17139 (4 edges), 61957 (8); `kbd67-case-minimalist-v7.f3d` 402522, 402785 (8) |
  | one closed spline edge of a Form's surface | `7-7 Example File.f3d` 12659, 12693; `7-7 End File.f3d` the same and 14914, 14948; `DecorativeVase.f3d` 8915 |
  | one run of 7 edges of several kinds | `butane torch v2.f3z` 1472 |
  | sketch curves, with curves or a point inside | `2-17 Surface Modeling Example File.f3d` 1166 (4 lines, 2 splines inside); `BiomecanichalLegProsthesisPrototype.f3d` 398 (a spline in space, a sketch point inside) |
  | 5 regions, 13 holders inside, 4 bodies | `vz200.f3d` 61525 |

- **What takes the surface**: a Stitch in both `7-7` files and the Vase; nothing in `2-17`, whose Patch is
  the last feature; other features in the rest.
- **Open**: F; the u32 that is 2, or 0 in `kbd67` and in `Monitor` 61957; the f64 -1; which of
  what lies inside is a rail and which a point beyond its class; `vz200`'s 5 regions
  against 4 bodies.
- Smallest: `2-17 Surface Modeling Example File.f3d`; with a Stitch, `7-7 Example File.f3d`.

#### Stitch

A feature `16722593` (name text `SurfaceStitch`): surface bodies joined along their edges to one
body, a solid when they close. 18 objects, copies of a design counted, in `7-7 Example File.f3d`
12723, `7-7 End File.f3d` 12723 and 14978, `DecorativeVase.f3d` 8945, `Monitor_5-Zoll.f3d` (4),
`vz200.f3d`, `Motorcycle Suspension Linkage.f3d` 9907, `SMBeeHive1.2.f3z` (5) and
`Air_Quality_Sensor_Assembly.f3z` 26724, 27588, 28452. Class version 0 in all.

- **The record** (from offset 19): `00`; a u8 and, when it is 1, a u32 0; a u32, the operation
  (4, a new body, in all); a u32 0; **a u8, whether the result is a solid**; a u32 count (1)
  of references, null or to a `2E3AC990` (Vase, Motorcycle); a u32 number of its place; a u32
  0; a reference to `1B3B4C67`; a u32 count and references to the **holders** `2CA5A1CD`, each
  with one selection `9716F783` of a body; a reference to the parameter item `D91D429C` of **the
  tolerance** (role `StitchingTolerence`, so spelled; 0.10 mm where looked at); *in stream 8 a
  u32 0*; a u32 count and references to the body **made**; a u32 count and references to the
  bodies **used up**, the ones the holders name; a u32 0; an s16 GUID (zeros); the list of its
  parts; the name text and the common end.
- **The u8** is 1 in the three of `7-7` and the three of `Air_Quality_Sensor_Assembly.f3z` (77 bodies
  each), 0 in the other 12. Compared with the stored bodies in `7-7` (solids) and the Vase (open).
- **Checked by the solids**: SolidCraft's patches of the two rims of `7-7`'s Form, stitched with the
  Form's surface at 0.1 mm, give the file's body: 50861.664309 mm³ and 12222.786001 mm² (12723),
  9694.920209 mm³ and 7858.384856 mm² (14978).
- **Open**: `2E3AC990` and `1B3B4C67`; a Stitch into anything but a new body.

#### SurfaceTrim

A feature `FF1741AE` (name text `SurfaceTrim`): a surface body cut along another body or a
plane, pieces of it removed. Class version 0 in the three looked at: `Prusawire.2026.R1_Modeled_Belts.f3z`
design 9 (`M3 hex nut T-Nut 3030 v3`) 1685, `Motorcycle Suspension Linkage.f3d` 10041 and 11875.

- **The record** (from offset 19): `00`; a u8 and, when it is 1, a u32 0 (0 in 11875); a u32
  count (1) and a reference to **the pieces** `DA2BF3FE`; a reference to the holder `2CA5A1CD`
  of **the tool**; zero bytes, 12 in the T-Nut and 8 in the Motorcycle file (not understood);
  a u32 count (1) and a reference to the holder of **the body cut**; an s16 GUID (zeros);
  `00 00 00`; the list of its parts (the two holders and their selections); the name text and
  the common end.
- **The tool's holder** has one selection: of a body `9716F783` (with its body record and a
  face copy) in 1685 and 10041, of a plane in 11875. **The cut body's holder** has one
  selection `9716F783` with the body record.
- **The pieces `DA2BF3FE`** list recipe objects, 3 in the T-Nut and 5 in both of the Motorcycle
  file, each with tags and the text `bounded_face_recipe_data`: the pieces of the cut body the
  designer picked. Whether a picked piece is kept or removed is not decoded, nor which piece a
  recipe names.
- **What it kept is read from the feature behind it**: the Thicken 1713 of the T-Nut picks five
  face selections whose copies are records 37 to 41 of the blob, tags (`10`, `11` or `12`,
  [306]) and (the same, [307]): the five faces the trim's step keeps of the eleven the two
  surfaces had. The tool's body stays (step 6 of the T-Nut's blob holds it unchanged).
- **Checked by the steps**: SolidCraft's trim of the T-Nut's extruded surface (124.5563 mm²,
  3 faces) along the other (239.647 mm², 3 faces), keeping the pieces at a point of each of
  those faces, gives the file's step: 66.1832 mm², 5 faces. The Thicken behind it then gives
  763.9294 mm³ against the file's 763.9276.
- **Open**: the pieces object; a trim along a plane; a trim with no Thicken of faces behind it.

#### SurfaceOffset, SurfaceExtend, SurfaceRuled and SurfaceDeleteFace

Looked at in `Motorcycle Suspension Linkage.f3d` (component `Linkage LH`; the three files of that
name are one file) and `Powersports Water Pump.f3d` (`Base Plate`). Each record is `00`, a u8
with a u32 0 when it is 1, and then:

- **SurfaceOffset `1589BC73`** (class version 0; 9060): `00`; a reference to the parameter item
  of **the distance** (0 in 9060 and in `Base Plate` 5294: a copy of the faces); a u32 count (1)
  and the body record **made**; a u32 0; a u32 count (1) and the holder, whose selections
  `5662F619` name **the faces** (five of the solid in 9060); the GUID of zeros, the parts, the
  name. In the blob the feature takes two steps, the second without a change. Its step is
  the faces as they are: SolidCraft's `surface.offset` at 0 of the five faces gives 1637.4301 mm²
  in 5 faces, the file's. In `Base Plate` the face offset is a cylinder of radius 755.142 mm
  that is no face of the component's own bodies.
- **SurfaceExtend `D2BCAE08`** (class version 1; 9270): a u32 0; a u32 1 (not understood: the
  kind of the extension, presumably); the parameter item of **the distance** (8.89 mm); two
  u32 0; a u32 count (1) and the holder, whose selections name **the edges** (15 in 9270, their
  copies straight and circular edges of the offset's body record); the GUID, the parts, the
  name. Its step: the same five faces grown to 4109.7216 mm². Fusion ends the extension of an
  edge square to the edge; the corner between two extended edges is filled.
- **SurfaceRuled `BB4EDD5D`** (class version 1; 9660, 9746): `00`, `00`, `01`; two parameter
  items, **an angle** (-25.2117 in 9660, its item with a u32 1 where the other has 0) and **the
  distance** (15.24 mm, 17.78 mm); a u32 1; a u32 count (1) and a holder with one selection
  (the edges ruled from); a u32 count (1) and the body record **made**; a u32 0; a u32 count
  (1) and a second holder with one selection (not understood); the GUID, the parts, the name.
- **SurfaceDeleteFace `2C122D9F`** (class version 0; 11 in `Linkage LH`, 9587 the first): the u8
  is 0; seven zero bytes; a u32 count (1) and the holder with **the faces** (one selection each
  in the two looked at); the GUID, the parts, the name. It is not DeleteFace's layout. Each
  takes faces off a surface body and leaves the rest open.
- **The Stitch 9907 behind them** joins three surface bodies into one that stays open
  (1062.9392 mm², the sum of the three), which a Thicken (12008) makes the solid.
- **Two bodies of step 13 and later of `Linkage LH`'s blob are not read**, also as open bodies:
  "malformed coedge (partners run the same way)", "edge shared by more than two faces".
- **Open**: all four as far as "not understood" says; none is read by the importer, since
  SolidCraft does not build the first SurfaceExtend of either file (REFUSALS.md "Surfaces
  extended").

#### Split

A feature `65CA3206` (class version 0; named `Split` in 462, `Teilen` 34, `Dividir` 2) cuts
bodies in pieces: 498 in 113 files, 485 in a feature list, 13 in a timeline only.
**Splitting faces is another class**, `7C5886AE` SplitFace ("SplitFace" below).

- **The record**, all 498 read by one layout: the header; a u8 0; a u8, 1 with a u32 0 behind
  it (471) or 0 (27); **a u8, 1 in 457 and 0 in 41**; a u32 1 and a reference to a `2E3AC990`
  (391) or null (107), with a u64; then lists (u32 count, references) up to the s16 GUID: the
  **tool's holder `2CA5A1CD`**; an empty list in 292 (stream versions 5, 8), not in 206 (3, 4,
  5); the **body records `D26351F0` it made**; an empty list; the **holder of the body
  split** (none in 7). Then the GUID (zeros in 479), `00 00 00`, a u32 count and the parts
  (exactly the holders and their selections, 498 of 498), a u32 (not understood), the name, a
  u64, the user's name and the common end, whose last reference is the item list.
- **The body split** keeps its record and its maker; **only the other pieces get new
  records**. The list of made records equals the records whose maker is the Split in 498 of
  498: one in 408, two in 63, three or more in 20, none in 7. One body is split in 479, two to
  six in 11. It was made by an extrude in 185, a base feature 130, **an earlier Split 109**, a
  Mirror 12, a Revolve 11, a Combine 9, others 42.
- **The tool** is what the first holder selects, told apart by the classes behind the selection:

  | Tool | Splits |
  |---|---|
  | a plane: `90055C05`, a u64 at byte 21 with the id of the work or origin plane, whose frame `CC54ECAD` has point, u and v (nine f64 from byte 22, cm) | 198 (5 without a frame, `Halo Assembly.f3z`, 43983); two planes 4 |
  | a face `5662F619` with its recipe | 155; two faces 5 |
  | a body `9716F783` | 38; two bodies 3 |
  | one sketch curve `E2CEFD18`: circle 38, line 17, spline 4, `98E8921B` 1 (perhaps an ellipse), no copy 1 | 61 |
  | several sketch curves | 34 |

- **The byte that is 0 in 41 is probably "extend the tool"**: 26 of the 41 Splits by bodies
  have 0, where nothing is to be extended, 4 of 198 by one plane, 1 of 155 by one face, 9 of the
  72 by one or two curves. Inferred; no design shows the two values on the same tool. The
  bodies of the 5 by a plane or a face with 0, and of 2 by a plane with a GUID that is set
  (`Halo Assembly.f3z`, 101588 and 101612), are cut like the others.
- **Plane: the body split keeps the side against u × v, the new pieces are on the side of
  u × v.** Vertices of both bodies in the `.smbh`, one plane, one body, one new piece:
  about 124 of the Splits with a verdict agree, 78 with both bodies strictly on their sides.
  20 disagree, all in three designs: `Case_Revision 1 v14` to `v52.f3d` with
  `SmartBike2k Assembly v5.f3z`, 32432 (the next Split, 32775, agrees), one part of
  `Prusawire.2026.R1_Modeled_Belts.f3z`, 15275, and `DECODE_Differential_Turret_Fusion360.f3z`,
  122671. Nothing found in the record or the frame tells them apart: **cause open**. The rest
  gives no verdict (bodies gone, joined or moved later, blobs over 12 MB not read).
  In `2602e-worlds-robot.f3z` the base bodies of 16 components give the proof from before the
  split: their vertices read beyond the plane are found in the new piece (all but one or two
  each), those before it in the body split (8; in the other 8 it was moved afterwards).
- **Planar face: the body split keeps the side against the face's outward normal**: 62 agree,
  one disagrees (`oat_guide_scope.f3z`, 7099), 4 have both bodies on one side (changed later).
- **The plane and the face stand where the holder's transform puts them** ("The holder's
  transform"): the plane of the cut is the transform times the frame, or times the face's
  stored copy. The transform is a matrix, never the identity, in 18 of the Splits by
  one plane and in 7 of those by one face; else the identity, null only where the plane
  has no frame.
  Vertices of the bodies against the plane with and without it:
  - Plane, 12 read: in 10 the two planes differ, and in all 10 a body has vertices on the moved
    plane (2 to 79 of them) and none on the frame's own. Both bodies touch it from their
    own sides, the body split against u × v, in `Nozzle_Brush_Assembly_for_Kinematic_Mounts_Jaans
    v5.f3d`, 1069, and `Iteration 1.f3z`, 73437; in the others one of them
    ends short of it or reaches beyond, probably by later features (Nozzle Brush 680, 2586, 2689, 2913; `Carrot_Patch_V1.1 2.5kg version.f3d`, 11934).
    In Carrot Patch 18273 and 18313 the move is along the plane. 6 of
    `DECODE_Differential_Turret_Fusion360.f3z` not read (blobs over 12 MB).
  - Face, 4 read: the same in all (`Optical Path.f3z`, 12361; `Prusawire.2026.R1_Modeled_Belts.f3z`,
    8812 and 22361, both bodies on their sides; `CENTERSTAGE_Off_Season_Fusion360.f3z`, 15164).
- **A body as the tool is mostly a surface body.** The copy the holder's selection keeps
  ("Combine") is a record of the component's `.smb`. Of the 35 Splits in eight files:

  | The tool's copy | Splits |
  |---|---|
  | a sheet of one flat face | `Assem1.f3z`, 2989; `vz200.f3d`, 61790, 61944, 61977 |
  | a sheet of one spline face | `vz200.f3d`, 61911; `BiomecanichalLegProsthesisPrototype_Version2.f3d`, 1141 |
  | a bent sheet, 4 to 14 faces | `HapCompass.f3z`, 14782 (5 faces); `Monitor_5-Zoll.f3d`, 17475, 17508, 17541, 17574 (5); `SMBeeHive1.2.f3z`, 24175, 24220, 66353 (4), 24265 (6), 104306 (8), 104397 (14); `vz200.f3d`, 61238, 61271 (4), 7914 (8) |
  | a solid; each time the body is cut into three | `Halo Assembly.f3z`, 37782, 37806, 37830, 37854 (11 faces); `Micro Class Drone.f3d`, 65239, 67389, 69527, 71784 (10) |
  | no copy found; two made records | `HapCompass.f3z`, 23719, 23775, 49286 |
  | does not read ("partners run the same way") | `SMBeeHive1.2.f3z`, 96234 |

  Two more, `Monitor_5-Zoll.f3d`, 8471 and 20104, were not looked at.
  **One flat face cuts as a planar face does: the body split keeps the side against its
  outward normal.** `Assem1.f3z`, 2989: the sheet lies at x = 367 mm and looks along +x;
  `Arm02` holds the part before it (15616244.66 mm³), `for_arm` the part behind it
  (5524776.39 mm³), and SolidCraft gives both from the plane. The one design that shows it.
  Open: which record each of the three pieces of a cut by a solid has.
- **Each lump is a body of its own**: one plane makes two or three new bodies of one body in 8
  Splits (`macro keyboard v2.f3z`, 649: one piece below, two above). Which lump gets which
  record is not known; the body split can itself be cut into lumps on its own side
  (`EnderWire-Open-Initial.f3z`, 717: two of three new bodies on the negative side; `Robotito
  v3.f3z`, 24360: 24397 on the negative side, 24402 on the other).
- **Several planes or faces: the body split keeps the cell that is negative to all of them,
  and the list of made records is in lexicographic order of the signs, the first tool the most
  significant, negative first** (sign = the side by u × v, or by the outward normal). Vertices
  of the pieces in the `.smbh` against the planes:

  | Split | Tools | Body split | Made, in the list's order |
  |---|---|---|---|
  | `2307 MicroServo MG923B.f3d`, 1390 | z = −3 looking up, z = −19.8 looking down | the middle (−, −) | 1428 (−, +), 1433 (+, −) |
  | `DecorativeVase.f3d`, 826 | z = 77.5 and z = 3.5, both up | below both (−, −) | 869 (−, +), 864 (+, +) |
  | `Nozzle_Brush_Assembly_for_Kinematic_Mounts_Jaans v5.f3d`, 3451 | x = −21.7 and −41.7, both along −x | (−, −) | 3495 (+, −), 3500 (+, +) |

  In DecorativeVase the ids run against the list, so the list is what is in order. All three
  have parallel tools; no sample with tools that cross. Nozzle Brush 1536 (two planes, three
  pieces) agrees for the body split only; `Top_Assembly_081426a.f3z`, 669 (two faces) does not
  contradict.
- **The bodies the file keeps of a step (`--history-steps`) show the sides without the ids**:
  the body split keeps its place in the step's list, the pieces follow. Seen so for the bent
  open run of `Design 19 v1.f3d`, 364 too (the small piece, 189569 mm³, keeps the record).
- **One plane that leaves more than two lumps: the list of made records is in the order of the
  step's bodies.** `Nozzle_Brush_Assembly_for_Kinematic_Mounts_Jaans v5.f3d`, component `Purge
  Bucket--Large Vertical`, Split2: step 9 keeps 10445.92, 5177.19 and 12137.85 mm³, and the
  Combine behind it takes 1111, the second record, and gives 22583.77 = 12137.85 + 10445.92;
  Split3 the same (2628 is the 1720.55 that Split4 cuts). `uniDelta.f3z`, `endstop`, Split1:
  records 127880, 127885, 127890, step 7 keeps after the body 84.94 (at x 169), 4065.51, 84.94
  (x 188), and Extrude5 cuts 127885, the big one. SolidCraft makes 12137.85 before 5177.19 and
  84.94 (x 188), 84.94 (x 169), 4065.51, by no rule found: the importer tries the orders
  (MAPPING.md "Split"), and both components rebuild exactly in one of them. With several planes
  the step's order is another one (`MicroServo` 1390: 1433 before 1428).
- **Several bodies: each is cut into itself and one new piece, and the made records stand in
  the order of the bodies split**: `mira_propellers_guard.f3d`, 7083 (2651 gives 7124, 7076
  gives 7119); `Rover_Full.f3d`, 60725 and 61406 (five bodies and five pieces each).
- **Sketch curves** cut along the sketch's normal. The selection is `90055C05` with a pick
  `E2CEFD18` whose last two fields are the sketch and the curve's number, as for a sweep's
  path. Which side keeps the record, by the vertices (left and right as seen against the
  sketch's normal, n × direction is left):
  - **A closed run (circle, slot, polygon; about 40 Splits): the inside**; the new piece is
    outside, whichever way the curves run (`Motorcycle Suspension Linkage.f3d`, 14377; many
    of `Micro Class Drone.f3d`; there 38952 has two pieces outside, 39037 and 39039).
  - **One open line: the left of its direction**, in all with a verdict: `torch extender.f3d`,
    2286; `Carrot_Patch_V1.1 2.5kg version.f3d`, 16621 and 19834; `Arms_Body v1.f3d`, 48819;
    `Annelise.f3z`, 31441; `FlangeCutter.f3z`, 3499; `Micro Class Drone.f3d`, 74057, 76364,
    78716, 81113. One spline: left too (`Annelise.f3z`, 109437); `SMBeeHive1.2.f3z`, 104436,
    no verdict.
  - **An open run of several curves is not settled.** Right of the first curve listed:
    `Design 19 v1.f3d`, 364; `plate - F3D.f3d`, 13944, and `case bottom - F3Z.f3z`, 8484 (two
    lines one behind the other, both starting in the point between them); `Annelise.f3z`,
    28593; `Raspberry Pi 5 Case.f3z`, 31518. Left of it: `Robotito v3.f3z`, 2666, and
    `Micro Class Drone.f3d`, 64970, 67120, 69258, 71515. Ruled out as the cause: the last
    curve's own direction, the lowest number, the turn at the first corner (28593
    contradicts), the byte that is probably "extend".
  - **Curves that do not join**: `FlangeCutter.f3z`, 10348 (two parallel lines): the body split
    is left of both, 10398 right of both, 10403 left of the first and right of the second,
    which is not the order of the planes; 170948 (three lines): the body split (+, +, −), made
    177668 (+, +, +), 170998 (+, −, −), 171003 (−, −, −), + the left; probably edited since.
- **No body holder** (7): `Carrot_Patch_V1.1 2.5kg version.f3d`, 16574, names no body and made no
  piece; what it cut is not known.
- Not looked at: which piece keeps the record for bodies and curved faces (cone 16, spline 3 of
  the faces whose copy was found; 23 have no copy in a blob). The one file a curved face alone
  holds back is `4-4 Sample File.f3d`, 2006 (a spline face).
- Samples: plane `round_hydrogel_mould_smaller v5.f3d`, 2029 (stream version 5), `7.000 HS
  Shaft.f3d`, 356 (8), `3777 TT Motor.f3d`, 1612 (3), `Voron_Design_Cube_v7.f3d`, 1889 to 2211
  (4; eight in a chain); face `4-4 Sample File.f3d`, 2006; body `HapCompass.f3z`, 23719; circle
  `Motorcycle Suspension Linkage.f3d`, 14377; lines `Micro Class Drone.f3d`, 74057 and 64970;
  spline `Annelise.f3z`, 109437; the first byte 0 `Nozzle_Brush_Assembly_for_Kinematic_Mounts_Jaans
  v5.f3d`, 2689; no body holder `Carrot_Patch_V1.1 2.5kg version.f3d`, 16574.

#### SplitFace

A feature `7C5886AE` (class version 1; 37 in 8 files) divides faces of a body along a tool; the
solid stays as it is.

- **The record**, all 37 read by one layout, near a Split's: the header; a u8 0; a u8, 1 with a
  u32 0 behind it or 0; a u8 0, a u8 1, a u32 0; **a u8, 1 or 0: "extend the tool"**; a u32 1 and
  a reference to a `2E3AC990`, a u64; then lists (u32 count, references) up to the s16 GUID: the
  **tools' holders `2CA5A1CD`**, two empty lists (stream version 4) or three (5, 8), the **holder
  of the faces divided**. Then the GUID (zeros), `00 00 00`, the parts and the name.
- **The tool**, by the classes behind the first holder's selections:

  | Tool | In |
  |---|---|
  | a body `9716F783` | `SMBeeHive1.2.f3z` 12, one of them with three holders |
  | one, two or four faces `5662F619` | `SMBeeHive1.2.f3z` 10, `vz200.f3d` 6214, `EnderWire-Open-Initial.f3z` 3 |
  | a plane `90055C05` with its frame `CC54ECAD` | `Teaching+Wall+IND (1).f3z` 3, `Vase.f3d` 830, `vz200.f3d` 110944 |
  | one or four sketch curves `E2CEFD18` | `Watch Mount v1.f3d` 4, `Bottle Sample.f3d` and `Bottle Sample - Small.f3d` 15694 |

- **The faces** are selections `5662F619` as an OffsetFaces', one to eight.
- **The byte "extend" is inferred** from its place, which is that of a Split's, and from its
  values: 1 for all five planes, 0 for the most bodies, 0 for the line of `Watch Mount v1.f3d`
  2378, whose ends lie on or beyond the outlines of its two faces. No file shows both values on
  the same tool.
- **Evidence**: `Tray Small` and `Tray Medium` of `Teaching+Wall+IND (1).f3z` (a plane through four
  side faces, whose lower halves an OffsetFaces then moves 10 mm inwards) rebuild to the stored
  solid, 60 faces as there. The division alone changes no volume and no area, so
  a wrong one shows only in what a later feature does with the pieces.
- **Curves without "extend"** that make a loop divide the faces they cross: with the loops of four
  lines of SplitFace4 and 5 of `Watch Mount v1.f3d` SolidCraft's body has the faces of the file's step.
- **A division of nothing** stands in the timeline as any other: SplitFace6 there is a rectangle that
  touches the picked face along its border only (y = 41.75), and the file's steps before and
  behind it have the same faces.
- **Open**: the tools that are bodies or several faces; whether open curves without "extend" that end
  inside a face divide it at all.
- Smallest: `Vase.f3d` 830 (a plane); `Watch Mount v1.f3d` 2378 (a line).

#### DeleteFace

A feature `29EF07D3` (class version 0; named `DeleteFace` in 2181, `Fläche löschen` 45,
`SuprimirCaras` 10) removes picked faces and closes the gap: 2236 in 160 designs (stream
versions 8: 1313, 5: 742, 3: 121, 4: 59, 7: 1), 2207 in a feature list, 29 in a timeline only.

- **The record**, all 2236 read so to the end: the header; a u8 0; a u8, 1 with a u32 0 behind
  it (459) or 0; then lists (u32 count, references): an empty one, the **body records
  `D26351F0` it made** (empty in all but about 7, e.g. `Monitor_5-Zoll.f3d`, 66320), one more
  empty one in stream versions 5 (most), 7 and 8, and its **holder `2CA5A1CD`** (none in 2,
  `Cable_Chains_24mm_holes.f3d`, 16234). Then an s16 GUID (zeros in 2187), `00 00 00`, a u32 count and
  the parts (exactly the holder and its selections), a u32 (not understood), the name and the
  common end, whose last reference is the item list. Two records have the made body in the
  third list (`f9e90b35b108808f65c9`, design 1, 65840).
- **RemoveFaces `84932AF7`** (class version 0; one in the corpus, `Two Button.f3d` 2202, on a base
  feature's body) is the same record: u8 0, u8 1 with the u32 0, three empty lists, the holder,
  the GUID of zeros. **Confirmed** as a DeleteFace: SolidCraft builds exactly the stored solid of
  `PinHeader_2x07_P2.54mm_Horizontal`. How it differs in Fusion is not known.
- **No option stands in it**: nothing about healing, nothing about tangent faces. A second
  class, `2C122D9F` SurfaceDeleteFace (80 in 7 designs), takes faces off a surface body and
  leaves the gap open ("SurfaceOffset, SurfaceExtend, SurfaceRuled and SurfaceDeleteFace").
- **The holder names the faces** as for OffsetFaces: selections `5662F619` (class version 2 in
  4437, 3 in 1278), one for each face: one in 1722 features, two in 200, three in 81, four in 66,
  more in the rest. Two selections have no recipe (`Z_Axis_Stepper_Mounts.f3d`, 17685), two an
  `edge_recipe_data` (`4c2028a7ea375de7ae2f`, design 2, 514538). The first entry of the recipe is
  the picked face's tags, the others are its neighbours' (mostly exactly, else some of them).
  The bodies: one in 2218, two in 14, three in 2; made by a base feature in about 1360, an
  extrude 544, a Mirror 132, a Split 132.
- **The picked faces are kept as they were before**, each as a body of one face in the `.smb`: of
  5517 selections 5459 have copies with exactly the tags and one surface, 18 with several
  surfaces, 38 no copy. 2078 of 2099 features have all. Surfaces: plane 1906, cylinder 1676,
  spline 991, cone 582, torus 274, sphere 30. In the final bodies (`.smbh`) the tags are gone
  for 5165 and still there for 350 (not looked at one by one).
- **The gap is closed by the neighbours in their own surfaces.** Proof: where a component holds
  a base feature and DeleteFaces only, the base feature's own body is the solid before and the
  `.smbh` body the one after. In all 26 such bodies (25 components, few different parts) **no
  new surface appears**, only extended and trimmed ones; a closed body stays closed, open
  edges of a body that had them before do not grow. 1 to 60 picks in one feature,
  planes, cylinders, cones and splines.
- **More faces can go than were picked**: in 20 of the 26 exactly the picked surfaces are gone,
  in 4 further ones went with them, the rest of a hole or boss that lost its place
  (`DIY_Electronics_Cabinet_v68.f3d`, 181959: 16 cylinders picked, 24 surfaces gone;
  design 24 of `a26a26d5165a618d0db8`, 226: 1 picked, 4 gone). In 2 the picks of a second feature are
  not found in the base body (`MPX_Electronics_Cabinet_v29.f3d`, 136563).
- **The neighbours' surfaces are known before the build**: a neighbour's entry has exactly the
  tags of a stored face, or it is a face merged of several, whose entry lists the tags of all
  of them; it has no copy with those tags and lies on the surface of each stored face that
  shares one. Evidence: the two spur gears of `Claw2D2 v41.f3z` (design 7, components 6500 and its
  mirror 7811; imported bodies of 482 faces, 384 splines). Their first two DeleteFaces take
  one plane each, the cut end of a tooth, through the gear's axis. 6500 `DeleteFace1` (32139):
  beside it four spline faces (tags 341 to 344) and a face of 27 tags; every stored face
  that shares one is a cylinder of radius 16.5885, the root cylinder, and so is the
  neighbour in the solid. 7811 `DeleteFace2` (29419): four spline faces, a cylinder of radius
  18.2292, the root cylinder. The other two (32152, 29406) have the gear's two end planes
  beside them too.
- **On which side of a border the kept face lies** is told by its loop, as in a solid
  (docs/inventor/FORMAT.md section 6, "Loop": seen against the outward normal the face is
  on the loop's left). A coedge of a kept copy has no partner and names its edge; its sense
  says whether the loop runs against the edge. Without it a face on a closed surface is not
  told from the rest of that surface: a torus face between two circles, a cylinder between
  two closed curves that are no circles about its axis. Evidence: the four tori of `Pen Tip
  Add Features.f3d` (each between two circles, the point taken on the loop's left:
  SolidCraft's `delete_face` at those points gives exactly the stored solid), and on
  cylinders and cones a count that needs no loop direction: from a point on the face along
  the axis to the far end, the borders crossed are odd in number. Of 42 505 points taken on
  the loops' left on the picked cylinders and cones of 86 files with a DeleteFace (up to 16
  on a face), 42 389 are odd: 35 193 of 35 249 on cylinders, 7196 of 7256 on cones (the 116
  others not looked at: cylinders of 3, 5 or 6 edges, cones of 2 or 4).
- **The edges of a kept face lie on its surface only as near as they were fitted.** An edge
  between two curved faces is a spline 1.4e-4 to 5e-4 mm off a picked cylinder (`OpenEarable
  ExG Earplugs.f3d`, component `Earplugs v5`; `Flip Chip Tabs.f3d`); lines, circles and
  ellipses are on it to 1e-9.
- **Forms among the picked surfaces**: a cone record with a cross-section that is no circle,
  ratio 0.6428 (`deck_wire_covers.f3d`, `z_chain_lower.f3d`), 0.7071, 0.9063
  (`Prusawire.2026.R1_Modeled_Belts.f3z`), 0.2774 and 0.9392 (`OpenHornet Canopy Bow.f3z`),
  and cylinders that are circular only nearly: ratio 0.9999954885 at radius 2.0000090231
  (`Iteration 1.f3z`, 9 picks), 0.9999999273 at 3.0000002180 (`ESP32 Time Server
  enclosure.f3z`). Tori whose tube is not smaller than its circle: 0.35 on 0.05
  (`VZ330-AluZ-BedWago.f3d`), 5 on 5 (`Full Kit Rev2 Assembly.f3z`), 0.5 on 0.5, 17 on 8.669
  (`Prusawire...`). A picked face whose surface the shared reader does not give:
  `PrintNC_Logo.f3d` (components `Regular (1)`, `Regular (2)`), 8 components of 6 files.
- The cross-section's own frame says all of an elliptical cone: its point at the angle a is
  centre + r (cos a · major + ratio · sin a · (axis × major)), r as on a round one. The point
  so found on DeleteFace11's face lets `deck_wire_covers.f3d` read to its end; both solids of its
  `Wire_Cover_Left` hold a `VBL_SURF` (docs/inventor/FORMAT.md), so there is nothing to check it against.
- Samples: a cone, `PrintNC V4 Metalcutter V4.0.38.f3d`, 619456; tori, `Pen Tip Add
  Features.f3d`, 475 to 514 (four features); 30 planes and 30 cylinders,
  `MPX_Electronics_Cabinet_v29.f3d`, 155756; planes, then cones, `BKHM15_BF15_Risers_and_Stepper_Plates.f3d`,
  36329 and 36367; splines, `xy_joints.f3d`, 90046.
- Open: the u32 in front of the name; the u8 1 of 459; the GUID of 47; a byte 1 in the seven
  behind the names of 4 (`946b88961450785ccaed`, design 6, 6342).

#### Emboss

`C3A9ECCE`, class version 2 in all 17 Embosses looked at (12 files; sample
`Minimalist Wallet.f3d` 4828, sunk; `DecorativePieces.f3d` 10470, raised, on a cylinder;
`3D Label.f3d` 8183). After the header:

    u8 0; u8 properties (then their list); bytes 0, 0|1, 1
    ref Depth; ref 9B5B035F (the manipulator); ref Horizontal Distance
    u32 1; two u64, not explained (0x1AE/0x16C, 0xF5/0x13C, 0x47/0x1F3)
    ref Rotation Angle; ref the holder of the faces; ref Vertical Distance
    u32 1; ref the holder of the profile; 12 bytes 0; u32 1; ref the holder of the faces again

- The four items carry parameters of exactly these roles. **Depth below zero sinks the
  profile (Deboss), above zero raises it**: −0.127 cm (wallets), +0.5 (`DecorativePieces`),
  +0.15 (`Casing.f3z`), −0.03 (`Double Shear Assembly.f3z`), −0.0635 (`3D Label`). The other
  three are 0 in every sample: which way they count is not known.
- The faces' holder `2CA5A1CD` names `5662F619` selections with a face recipe: one face
  (`DecorativePieces`, `3D Label`), or every face that goes on tangentially from the picked one
  (76 in the wallets, 84 in `Wallet_mm.f3d`). Which was picked is not told; the profile lies
  over one flat face of them.
- The profile's holder names regions of a sketch (`4BD53E5A`) or a sketch text (`92F9A5F4`), as
  an extrude's.
- **Operations and tags**: an Emboss has three operation numbers, a < b < c ({331, 332, 364} in
  `Minimalist Wallet.f3d`). In the bodies stored after it a floor it sank has one tag
  `(N, [a, -c, b])`, one N for each region (431 to 441 for eleven characters), a side wall
  `(M, [a, -c])` with its own M, 488 and up, and what is left of the face at the sketch's side
  `(N, [a, -c])`. Later copies add more numbers behind. The side walls of a text run on in one
  series that does not start at 3. A series without a gap is a whole text also where it has fewer
  regions than characters, letters that touch being one region (`mcu_base_einsy v2`,
  design 155 of `Prusawire.2026.R1_Modeled_Belts.f3z`; `key caps`, design 7 of `macro keyboard v2.f3z`).
- **A text round a cylinder** (`LM8LUU v17` and `LM8UU v14`, designs 42 and 65 of the same
  Prusawire file, `Bottom Shell` of `Casing.f3z`): its floors and tops are cylinders, their edges
  the outline wrapped on them, kept as splines in space. No flat face shows the outline. Lead: unroll
  those edges by the arc length (next point), which gives it only as near as the splines are kept.
- **Confirmed** as an extrude on the flat face, sunk by the depth: SolidCraft builds exactly the
  stored solids of `Top` and `Bottom` of `Wallet _ Challenge Exercise_CAD.f3d` and `…_CAM.f3d`, and
  of `Bottom` of `Minimalist Wallet.f3d`.
- **Round a cylinder** (`DecorativePieces.f3d` 10470, the only sample: radius 50 mm, raised by 5,
  the sketch's plane along the axis and 18 mm off the wall): the profile is wrapped at its true
  size, not projected and not scaled for the plane's distance. A sketch point lies on the wall
  at the arc length its distance from the axis has in the sketch, −35.6719 to 35.3198 mm, at its
  own height along the axis (all 238 vertices of each cylinder within 1e-9 mm of SolidCraft's
  wrap of the same sketch from the plane that touches the wall). The sides stand square to the
  wall: the same angles on the top, a cylinder of 55 mm about the same axis. The volume added is
  the region's area × (55² − 50²) / (2 · 50). Open: whether the arc counts from the line where
  the plane would touch the wall or from the sketch's origin (here both lie at x = 0); a
  profile sunk into such a wall, a bore, a cone.

#### ReplaceFace

`8BD31492`, class version 1 (`SocketForLegProsthesis.f3d` 4524, 4547, 4570, 4593; `Robotito v3.f3z`
28379; `BiomechanicalLegProsthesisWithSocket.f3d` 1816). Not built yet. After the header: three
bytes 0; u32 1 and the reference to the holder of the **target**; u32 1 and the holder of
the **faces replaced** (both `2CA5A1CD` with `5662F619` selections); an s16 GUID of zeros; u32 n and
the parts (the holders and their selections); u32; the name.

- The order of the two holders is read from the shapes: in Robotito the first is one plane
  y = −3, the second two planes up to 0.04° off it, which become that plane.
- In the Socket a face z = −20 is replaced by a plane y = −32 or y = 24, square to it. SolidCraft's
  `replace_face` takes flat faces and a plane, also a tilted one, and refuses one square to
  the face ("breakthrough winding", a block's top). In the Biomechanical one the target is a
  spline surface.
- What it does, from the kept steps: Socket, steps 8 to 11: one shelf z = −20 each goes and the wall behind it, a
  cylinder of radius 30, runs down to the spline face. Robotito `Body1`, step 25: the faces of 9.62 and
  353.2 mm² beside y = −3 join the plane's face (2633.53 mm²). Biomechanical, step 6: the plane z = 9.8 (44.18 mm²)
  of a body of 268.41 mm³ becomes a spline face of 45.17 mm², 195.0 mm³.
- SolidCraft refuses each of them (`docs/fusion/REFUSALS.md` "Behind a feature that is not read").

#### Rib

`3ADC8F37`, class version 4 in all 9 Ribs of the corpus (5 in design 4 of `CNC-Router v34.f3z`:
20827, 20865, 21054, 21092, 22268; 4 in `Micro Class Drone.f3d`: 65424, 67574, 69712, 71969): a
wall under open sketch curves, filled to the body. After the header:

    u8 0; u8 properties (then their list)
    u32 n; n times (u64 id of the sketch line DCA267ED, u8 1)
    u32 1; ref the holder of the curves (2CA5A1CD -> 5A1BF548 -> the pick E2CEFD18 with
      the copy of its edge 50AEE8B4)
    bytes 0, F, 0, 1, 0, 0
    ref DraftAngle; ref FilletRadius; ref Thickness
    u32 0; u32 1; ref the holder of the body (2CA5A1CD -> 9716F783)
    s16 GUID of zeros; ...; u32 7 and the seven objects named above once more

- **Half the thickness lies on each side of the sketch's plane**, and the wall runs from the
  curve to the next face of the body, on the side the body is on: the stored walls of the
  router's ribs lie 2.5 mm to each side for a thickness of 5 mm. The curve may run on into
  the body: the line of 21054 goes on below the top of the base, and the wall ends there.
- **F is not explained**: 0 on 20827 and 20865, 1 on 21054, 21092 and 22268. It is not the side:
  two ribs that face each other share one value, and both values are centred and run to the
  next face.
- DraftAngle and FilletRadius are 0 in all nine: no sample shows which way they count.
- **Confirmed**: SolidCraft builds exactly the stored solids of `PLA-spacer 1 Y` (two ribs,
  106996.83 mm³) and `PLA-spacer 2 Y` (one, 94769.62 mm³) of the router from it.

#### Web

`0D9CECE3`, class version 2 (4 in the files up to 40 MB: `Box.f3d` 1749, component `Rejilla`; 12006 in
`3D Label.f3d`, `3D Label_CAM.f3d` and `3D Label _ Challenge Exercise_CAM.f3d`, copies of one design):
walls from open sketch curves along the sketch's normal, to the next face of the body. The record is a
Rib's with these differences:

- a u8 1 more behind the properties;
- the list of sketch lines names one line (Box 1663 of its 7, Label 12003 of its 5);
- the holders of curves are a list (u32 n, n references): Box 7 of one line each, Label 2, one of
  4 joined lines and one of a single line. A holder is one run of curves;
- F is 1 in Box and 0 in Label, not explained here either.

Half the thickness (Box 4 mm, Label 0.1 in) lies on each side of the curves. DraftAngle and FilletRadius are
0 in all, and no parameter holds a depth. **Confirmed** on Label: SolidCraft's web on the solid of the
step before gives the stored step, 28739.698981 mm³ and 18699.499903 mm². In Box the stored walls run on
into the round corners of the frame (REFUSALS.md "Builds, and is not the stored solid").

#### SnapFit

`E9290048`, class version 6, 8 in 3 files, all cantilever hooks and their grooves: `Dial Caliper Case.f3d` 5905 and
6080, 10496 and 10652; `Device Stand.f3d` and `Completed Device Stand.f3d` 8426 and 8570.

- **A pair of features makes one connection**: the first of each pair above has the hooks on one body,
  the second the grooves in its mate. Both share a GUID.
- **The record**, from byte 15: a u32 0; a u8 0; a u8 1 with a u32 0 behind it; `00`·8 `01` `00`·8 `01`; a u32
  count of places, for each a reference to a pick `CB4F4CC2` (-> `D95DBAC0`, the sketch) and a u64, the sketch
  point's number; a u8 0; references to **items** 0 to 11; a reference to the **placement** `7B6C3C2D`; a u8 0;
  a u32 count and the **points** `69EE2FA7` (kind 10); items 12 to 38; a u8 **1 for hooks, 0 for grooves**; 14 zeros;
  a u32 1 and the holder `2CA5A1CD` of the body (a selection for each place, all of one body); an s16
  GUID; a u32 0; a u32 count and the parts again; the name and the common end.
- **The 39 items** are there in every record, for all types at once; the letters are those in the
  parameters' own comments. In order:
  - 0 Beam Length B, 1 Transition Depth C, 2 Base Depth A, 3 Transition Width E, 4 Base Width D;
  - the loop: 5 Loop Length, 6 Side Width G, 7 Tip Length F, 8 Beam Length, 9 Loop Depth C, 10 Base
    Depth A, 11 Base Width D; 12 Depth DD; 13 and 14 Entry Angle a2, a1; 15 Hook Clearance L, 16 Hook Depth J,
    17 Rib Width M, 18 Hook Tip Length K;
  - the groove: 19 Deflection Clearance K, 20 Corner Radius R, 21 Groove Depth J, 22 Length Clearance M, 23 Groove
    Width L; the other type's: 24 Ramp Depth K, 25 Beam Clearance J, 26 Groove Length M, 27 Corner Radius
    R, 28 Ramp Angle a3, 29 Groove Width L;
  - the hook: 30 Exit Angle a1, 31 Tip Length G, 32 Hook Length H, 33 Hook Depth F, 34 Root Blend Radius,
    35 Rotation; 36 Undercut Corner Radius, 37 Undercut Length V, 38 Undercut Width U.
- **The frame**: the placement's z runs along the beam, y the way the hook catches, x across; the
  origin is the point, on the face. Rotation turns x and y about z, right-handed (90° in the Stand).
- **A hook** is one outline in y and z, D wide, half to each side, joined: (0, -DD), (0, B), (F, B + F / tan exit),
  G along z, then back by the entry angle to the height B + H, and the beam's back, the line through
  (-A, 0) and (-C, B) run on to both ends.
- **A groove** is two cuts, both to C + K into the body (y < 0): the opening, D wide from z 0 to B, from
  the face; the pocket, L wide from z B to B + H + M with corners R, from J + K outside the face.
- **Confirmed** on the solid of the step before: Case Bottom 66695.780256 mm³ and 61391.008044 mm² after the hooks,
  66661.536306 and 61415.690066 after the groove; Case Top 66989.479811 and 67090.844615 mm³: the stored
  steps. The Stand's stored steps have their corners where this puts them (rotation 90°, R 0).
- Open: the field that says the type (no other type in the samples); which angle is the entry's and
  which the exit's (50° in all, told by the names only); how deep a cut that ends inside the
  material goes (C + K fits, A + K does not: 10652 has A 1.1 and C 1; all go through the wall); a
  transition width that is not the base width, a root blend that is not 0.

#### Lip

`04CA8901`, class version 2, 2 in each of 2 files with the same records: `Device Stand.f3d` and
`Completed Device Stand.f3d` 1694 (the lip, on the lower half) and 1751 (the groove, in the upper), one pair with
one GUID. Decoded, not read by the importer: SolidCraft refuses it (REFUSALS.md "The Lip of the Device Stand").

- **The record**, from byte 15: a u32 0; a u8 0; a u8 1 with a u32 0 behind it; a u32 0; a u8 1; a u32 0 (what
  the zeros and the two 1 say is open); a u32 **0 for the lip, 1 for the groove**, the only difference
  between the two but the references; the items of E, A and a1; a u32 0; the holder `2CA5A1CD` of the **rim face**
  (`5662F619`, a face recipe); a u32 1 and the holder of the **edges** (`5662F619`, an edge recipe: the rim's inner
  edge); the item of a2; `F2A7590D` (-> the plane `5A1BF548` -> its frame `CC54ECAD`: here the split's, z 57.15 mm,
  normal +z); the items of D, C and B; 12 zeros; a u32 1 and the holder of the **body** (`9716F783`); an s16 GUID;
  `00 00 00`; a u32 count and the parts again; a u32; the name and the common end.
- **The seven items**, by role: `Height (A)` 0.1 in, `Width (B)` 0.045 in, `Shoulder Width (C)` 0, `Inside Angle (a1)`
  0°, `Outside Angle (a2)` 2°, `Reveal Height (D)` 0, `Clearance (E)` 0.002 in. Both records have the same values.
- **The lip**, from the bodies before and after (`Base`, steps 5 and 6: 43747.935611 to 44400.737041 mm³): a band along
  the inner edge, its section, outward from the edge and up from the rim: (0, 0), (B, 0), (B - A tan a2, A), (0, A).
  Swept round the stored body's edge by SolidCraft it is 652.852 mm³; the file added 652.801.
- **The groove** (step 7: 50607.583846 to 49896.435182 mm³): the rim face goes back by E (z 57.2008), and the pocket is
  the lip with E added on both sides (at x 37.871 and 36.629) and at its end (z 59.7408 = 57.15 + A + E). Not
  confirmed by a build: so drawn on SolidCraft's own half it takes 706.669 mm³, the file took 711.149.
- Open: C, D and a1 (0 in all), which way the edge's side is told, and an edge that is not the inner one.

#### Draft

A feature `F4163A07` (class version 2 in stream versions 3 and 4, 5 in 4, 5 and 8) turns
picked faces by an angle about the lines they meet a plane in. Read in the files up to 60 MB:
71 records in 31 designs of 24 files (class version 5: 54, 2: 17), all to the end.

- **The record**, from byte 19: a u8 0; a u8, 1 with a u32 0 behind it (52) or 0; in class
  version 5 a u32 3 and a u32 1 (all 54); a u8 **flip** (1 in 14); a u8 that is 1 in 70 and
  0 in one (`Air_Quality_Sensor_Assembly.f3z`, 1084: 33°, two faces); a u32 **sides**, 1
  in 69 and 3 in 2; a reference to the **item of the angle** and one to the item of a
  **second angle**; two f64 (not understood, below); one zero byte (version 2) or two
  (version 5); a reference to the **holder `2CA5A1CD` of the plane**; in version 5 a u8 0;
  a u32 1 and a reference to the **holder of the faces**; an s16 GUID (zeros in all 71);
  `00 00 00`; a u32 count and the parts (exactly the two holders, their selections and the
  two items); a u32 (not understood); the name and the common end.
- **The angles**: the items' parameters have the role `Angle1` and `Angle2` (66) or both
  `Draft` (5, class version 2: `Turbine.f3d`, 737; `3-8 Sample File.f3d`), unit deg. The
  first is 1° to 70° or negative (−1°, −15°, −30°, −45°, −75°; 8 records); the second is
  `0.0 deg` wherever sides is 1. In the two records with sides 3 (`Voron_Design_Cube_v7.f3d`,
  4140 and 4536) both are 20.5°: presumably the draft to both sides of the plane, the
  second angle the other side's (not proved on solids; 2 was not seen).
- **The plane's holder** lists one selection: a planar face `5662F619` in 62, whose recipe
  is a `face_recipe_data` of one entry as a Mirror's plane ("Mirror", "The plane"), or a
  plane `5A1BF548` with its frame `CC54ECAD` and name object `90055C05` in 9 (a
  construction plane, `Empty.f3z`, 2742, frame 7125: point (0, 0, 0.172), u × v = +z; an
  origin plane, `3-8 Sample File.f3d`, 213). A face's selection keeps a copy `C46D3EEB` of
  the face as a picked face's does (`z_joint_upper_x4.f3d`, selections 543 and 678, copies
  768 and 777; `324 NEMA-17 Stepper Motor.f3d`, 904, copy 214): the one-face body has the
  face's outward side as it was when it was picked. The faces that carry the recipe's tags
  do not say it: of the six stored with the tag (`2`, 484) of `z_joint_upper_x4.f3d` five
  have the surface's normal (0, 1, 0) reversed and one has it forward.
- **The faces' holder** lists the picked faces as a DeleteFace's does: selections
  `5662F619`, one for each face (1 in 46 records, 4 in 16, 2 in 5, 6 in 3, 5 in 1), recipe
  `bounded_face_recipe_data`, the first entry the picked face's tags; each kept as it was
  before, a body of one face in the `.smb`. In `3-8 Sample File.f3d` (stream version 4,
  class version 2; selections 216, 609, 2361) and in `324 NEMA-17 Stepper Motor.f3d` (891,
  selection 895) the faces' selections refer to an object `71D91267` and no recipe (not
  read). The second keeps a copy `C46D3EEB` (1737) of its face all the same, the first
  none: a lead for reading such a face from its copy alone.
- **What it does**, read from the bodies after each step (`--history-steps`; planes as
  outward normal and distance from the origin, mm). With n a picked face's outward normal
  and m the plane's normal, the face's new outward normal is n turned by φ toward m in
  the plane both span: n' = n·cos φ + p·sin φ, p the unit of m − (m·n)·n; **φ is the angle
  when the flip is 0 and its negative when it is 1**; the line the face meets the plane in
  stays. The angle is added to the inclination the face has, it is not counted from the
  plane's normal.
  - `258 1200mAh lipo.f3d`: Draft1 868 (flip 1, 45°) turns (0, −1, 0) at 29 of one body
    into (0, −0.7071, −0.7071) at 24.0416, the plane the face (0, 0.7071, 0.7071) at
    24.0416 of another body (the line y = 29, z = 5 stays); Draft2 897 (flip 0, −45°)
    does exactly the same to a third body.
  - `Empty.f3z`, the screw's design, 2742 (flip 1, 30°, the construction plane z = 1.72
    with normal +z, four faces): (0, ∓0.997564, −0.069756) becomes (0, ∓0.829038,
    −0.559193), 4° from the pull to 34°, the lines in z = 1.72 stay.
  - `Turbine.f3d`, 737 (flip 0, −15°, the plane a face in y = 0 with normal (0, −1, 0)):
    (0, 0, 1) at 90 becomes (0, 0.258819, 0.965926) at 86.9333.
  - **A cylinder along the plane's normal becomes a cone** that keeps its radius in the
    plane: `z_joint_lower_x4.f3d`, 707 (flip 0, 2°, the plane a face in x = −15.1875 with
    normal (−1, 0, 0)): a hole of radius 3.73 along x becomes a cone of half angle
    0.034907 with radius 3.73 at x = −15.1875, wider toward −x: the outward normal of the
    hole's wall turns toward m as a plane's does.
  - **m is the outward normal of the plane's face**, of a plane selection its frame's
    u × v. `z_joint_upper_x4.f3d`, Draft1 520 and Draft2 655 (flip 0, 2°): the plane's face
    lies on a surface of normal (0, 1, 0) with the sense reversed (its copies 768 and 777),
    outward (0, −1, 0); built with m = (0, −1, 0) the bodies after both Drafts are the
    file's after its steps 6 and 7 (`tools/fusion_depart.py`); the surface's normal would
    turn the faces the other way. In the four files above the face's outward normal is its
    surface's.
- Ruled out and open: the two f64 are no angle and no unit vector (0.00455015 and
  0.0244423 in `258 1200mAh lipo.f3d` 868; −6.84218 and 9.79334 in `3-8 Sample File.f3d`
  213; −0.0264836 and 0.0594854 in every copy of the screw's record 2742 in `Empty.f3z`
  and `Main.f3z`); the u32 in front of the name runs from 39 to 25688, once
  `ff ff ff ff`, and differs between those copies (39, 54, 129, 219); the byte that is 0 once may be the chain of
  tangent faces by its place beside the flip (not proved: no step was compared); the
  u8 1 of 52; what a Draft does to a face that is no plane and no cylinder along m.

#### Mirror

Class `D1728651` (version 0 in all; a feature: its base is the feature class): 478 in 192
designs of 124 files, 467 in a feature list and 11 unlisted, all 478 items of a timeline;
named `Mirror` 471, `Espelhar` 7. A mirror of components is another class (`71BBEDD5`
MirrorComponent) and not looked at here. Sample: `EtteGit__EnragedRabbitProject/usermods/
Printable_drag_chain/CAD/Parametric Cable Drag Chain.f3d`, object 22013 (below).

- **The record**, after the header: a zero byte; a byte 0, or 1 with a u32 0 behind
  it (attributes, none seen); a reference to the **definition** `C444E6AD`; one to the
  **result map** `8DB90DAE`; in the newest layout a u32 0 (`TinyEngineerHalloween.f3d`
  object 5106274: nothing in the record says which layout, the list that ends at the
  eight zero bytes and the GUID does); a u32 count and so many references to the **body
  records of the bodies it made**; eight zero bytes; an s16 GUID of zeros; three zero bytes; a
  u32 count and the parts (the result map, the item `A085449A`, a parameter item
  `D91D429C` in most, the holder of what is mirrored with its selections, the holder of
  the plane with its selection); a u32; the name; the common end of a feature with the
  item list last.
- **The bodies it made** are the body records that name the Mirror as their maker: the
  list in the record is exactly that set in 476 of 478 (the two others list none and two
  records name them: `PrintNC-V3.0.f3d` object 886486 and object 48843 of a design of a
  `.f3z`). In the sample the record lists 22057, the record of body 22053, whose maker
  is 22013.
  A copied join that touches no body is a body of its own: Mirror 966 of `Gripper v0` (`Robot
  Assemble.f3z`) selects Extrude3 and the three fillets on it (977, 981, 985, 989), changes the body
  276 and makes the one record 1040, which Move1 (1041) names.
- **The definition** `C444E6AD` (versions 0 and 1): two zero bytes; then, not in the
  oldest layout (stream version 3 and some of 4: the plane's holder follows at once),
  **a byte that says join** and a reference to a parameter item `D91D429C` or none (one
  zero byte); the reference to the **plane's holder** `2CA5A1CD`; from the second
  layout on a u32 count and so many body records (the bodies a mirror of features
  changes; none for a mirror of bodies); a u32 0 in the newest layout; a u32 (0, 1, 2:
  not understood, 2 in most); **the kind, a u32: 2 bodies, 1 features, 0 faces**; four
  bytes `ff` in the newest layout; the bytes `01 01 00 00 00 02`; zeros; a u64 and a
  short text or two references to `AD719C1A`; the item `A085449A`; the Mirror; the
  **holder of what is mirrored**; a u32 0.
- **Join or new bodies**: with the byte 0 (or none) a mirror of bodies makes body
  records, with 1 it makes none: of the 257 mirrors of whole bodies 213 have 0 or no byte
  and all of them made records (as many as selections in 199, more in 14: a body of
  several pieces is a lead), 44 have 1 and 43 of them made none (one made 1 from 2
  selections, `VZ330-AluZ-BedWago.f3d` object 2272). Fusion's dialog offers the
  operations Join and New Body for a mirror of bodies; the byte is that choice.
  **Joined, a copy that touches no body is a body of its own and has a record.** Object 2272
  mirrors the bodies of records 342 and 1152 and lists the one record 2323. The bodies the
  file keeps of its step: before it two, 12584.787380 and 2900.842777 mm³; after it three,
  13680.666956 (the first, joined with its copy that overlaps it), 2900.842777 where it was
  and 2900.842777 at x 118.7 to 128.7 mm (the copy of the second, which touches nothing).
- **A holder** `2CA5A1CD` lists its selections (`selections` in "Combine") and holds a
  u32 type behind them (after two zero bytes, a u32 1, a reference to `2DF7DA30` and a
  u32 0): 8 for bodies, 4 for features, 16 for faces, 5 for the plane.
- **What is mirrored**, by the class of the selections and the definition's kind (478):
  | what | selections | plane named by | count | sample |
  |---|---|---|---|---|
  | whole bodies (kind 2) | `9716F783`, each naming one body record | `5A1BF548` | 214 | the sample; `Micro Class Drone.f3d` 70561 |
  | whole bodies | `9716F783` | a face `5662F619` | 43 | `Concept Car CAD Project.f3d` 844 |
  | features (kind 1) | `5A1BF548` → `90055C05`, whose u64 is the feature's object id | `5A1BF548` | 190 | `Voron2_Bed.f3d` 2062 (Extrude 2005 and 1096 about plane 214) |
  | features | the same | a face | 4 | `Ahmedshaikh77__Fusion-360/Basic Designs/Design 13 v1.f3d` 1009 |
  | faces (kind 0, type 16) | `5662F619` | `5A1BF548` | 16 | `Design 4 v1.f3d` 1293 |
  | kind 0, type 8 | `5A1BF548` (7), `5662F619` naming a body record (3) | `5A1BF548` | 10 | `screw_handle.f3d` 721, `1739 Pizero Large.f3d` 631 |
  | kind 0, type 16 | `5A1BF548` | `5A1BF548` | 1 | `Exercise4_ToolSet/ToolsSet.f3d` 3120 |
  The mirrors of features made a body record in 8 of 194 only (the copies of joins and
  cuts change the bodies the definition lists). What the ten of kind 0 with the type 8
  mirror was not worked out.
- **The plane**: the one selection of the plane's holder. A selection `5A1BF548` names
  the plane as a sketch's does ("Sketches"): its frame `CC54ECAD` (three zero bytes, then
  nine f64: a point, u, v, in cm in the component's coordinates) and through `90055C05`
  the plane's object id, an origin plane `8D424E29` or a construction plane. A selection
  `5662F619` names a planar face by its recipe ("The face a selection names"); no frame.
  **The recipe of a plane's face** is named `face_recipe_data`, not
  `bounded_face_recipe_data`, laid out the same, and holds **one entry: the tags of the
  picked face** (the faces around it are not listed). Recipe 1801 of `Angular Transmitter
  Mechanism v0.f3d` (Mirror 1751), behind its head: `00 00`, u32 1, u32 3, u32 1 entry,
  u32 2 tags, (`6`, 331) and (`6`, 332), u32 0 (the second list), the name, u32 0,
  `ff ff ff ff`. Proved by the stored faces: of the 40 Mirrors about a face in the files
  up to 100 MB (blobs up to 25 MB), the faces that carry exactly the entry's tags lie in
  one plane in 38 (1 tag 27, 2 tags 5, 3 tags 3, 4 tags 3; the sample: four faces of the
  `.smb`, all in z = 0); in `UAV_V1.f3d` recipe 6433 no stored face carries the tags;
  recipe 29094 of `Shifter Cover.f3d` has a second list and its two tags stand on two
  stored faces apart and together with others on a third, none with exactly the two.
  **The picked face's kept copy gives the plane without the tags**: the selection's
  `C46D3EEB` names it as every face selection's does ("The roots: which kept face is a
  selection's"). In `Shifter Cover.f3d` (Mirror 29070) it is the plane x = 0.0002 mm, about
  which the bodies the file keeps of the Mirror's step are symmetrical. In `UAV_V1.f3d` the copy gives a
  plane too. In the 21 other Mirrors about a face of the files up to 30 MB whose plane was
  asked for (15 files), the copy and the tagged stored faces lie in one plane.
  The plane is that of the faces as the file stores them: where the face stood when the
  Mirror was made is inferred to be the same, and the solids decide (below).
- **The result map** `8DB90DAE`: two zero bytes; a u32 2 and two references to
  `C46D3EEB`; a u32 count and for each selection of what is mirrored its reference, a
  u32 1 and a reference to a `C46D3EEB`. Not read further.
- **Unlisted Mirrors** (11): 10 of features, 1 of a body
  (`5906 Proto Doubler PiCowBell.f3d` object 5950), each an item of the timeline as the
  listed ones ("Features the feature list leaves out"). Its copy (Body 5982) is moved by Move1 and
  then repeated by the rectangular R-Pattern3 (6168, count d50 = 20, spacing d52): built so, the
  component has the 41 bodies of step 87 (739.265978 mm³, 1267.72859 mm²).
- **Checked against the stored solids** (SolidCraft's mirror of the selected bodies about
  the frame's plane, the histories built whole): new bodies about a construction plane,
  `Prusawire.2026.R1_Modeled_Belts.f3z` design `c30575af…` (`20T v3`: an extrude, the
  Mirror, a Move of the copy; both stored bodies equal); joined about the origin plane
  YZ, `EnderWire-Open-Initial.f3z` component `2040 Forward Bed Beam Spacer` (the one
  stored body equal). No more of the corpus's Mirrors of bodies stand in a timeline
  that is read whole. A joined copy that does not touch its source: "Join or new bodies"
  above.
- **Mirrors of features, checked against the stored solids** (SolidCraft's mirror of the
  features the selections name, about the plane, the histories built whole; each
  component's solids equal the stored ones): about an origin plane or a construction
  plane, joins and cuts copied, `KOEGlike__hackxpansion/website/animation/mockup.f3d`
  component `Body` (Mirror1, object 1072), `Basic Designs/Design 17 v1.f3d`, `Design 23
  v0.f3d`, `Angular Transmitter Mechanism v0.f3d` component `Fork`, `6-10 Example
  File.f3d`, `6-11 Example File.f3d`, `Top_Assembly_081426a.f3z`,
  `ESP32_TouchDown_Case.f3z` component `Bottom`, `mira_assembly.f3z` component `Suporte
  Jetson`; of a Cylinder, `Cardan Joint v1.f3d` component `Yoke`; **of a Mirror** (the
  selection names the earlier Mirror's object id as any feature's), `Advance Design 1
  v1.f3d` component `Base` (Mirror3 of Hole2 and Mirror2). So the selections' u64 is
  the feature and the frame the plane, for a mirror of features as for one of bodies.
  Not equal: `Basic Designs/Design 21 v1.f3d` (9 extrudes, 11 fillets, two circular
  patterns and the Mirror: Fillet11 differs, not the Mirror, docs/fusion/REFUSALS.md) and
  `Bottom_Battery` of `ESP32_TouchDown_Case.f3z` (the same component of
  `ESP32_TouchDown_Case_with_Grid.f3z` is equal).
- **A Mirror or pattern of a Mirror or pattern** stands for the copies the inner one made and
  not for the features they are copies of: whoever wants those too selects them beside it
  (`Base` above: Hole2 and Mirror2). SolidCraft's does the same, so the ids are written as
  they are selected. Whole histories equal to the stored solids that way: a Mirror of a
  CircularPattern, component `Heim Joint` of `Flip Chip/Motorcycle Suspension Linkage.f3d`
  and of its left and right hand files; of a RectangularPattern, `Bottom` of `Storage
  Bin.f3d` and `Basic Designs/Design 14 v1.f3d`; of a Mirror, `Design 13 v1.f3d` and `Jaw 6`
  of `Six Axial Cobot.f3d`; a CircularPattern of a Mirror, `Base` of the same file; a
  RectangularPattern of a RectangularPattern without the first one's source, `ice cube tray
  v1.f3d` (R-Pattern2 of R-Pattern1 alone; Extrude2 is repeated by R-Pattern3).
  **Of a Mirror of whole bodies** too: R-Pattern3 (6168, kind 1) of `5906 Proto Doubler
  PiCowBell.f3d` selects the Mirror 5950 (holder 6176, selection 6179 `5A1BF548` with
  `90055C05` 6182) and repeats the body that Mirror made (Body 5982) as it stands then, moved by the
  Move1 between them. A Mirror or a circular pattern of such copies is not seen in a file.
- **The plane's transform**: the plane's holder names one `2DF7DA30`, which takes the frame
  from the coordinates of the component that has the plane to the Mirror's. It is not
  the identity in 9 of the 31 Mirrors of `PrintNC-V3.0.f3d` and in none of the other `.f3d`
  up to 40 MB. Object 1712766 of it (component `X Rails`): the frame at z = −34.5 mm, the
  transform −102.11 mm along z, the stored bodies mirrored about −136.61 mm. SolidCraft builds exactly
  the stored bodies with the plane so carried: `X Rails`, `M6x12 Dome (Y Roller > Carriage)` (its
  copies lie about x = 598.5 mm, its frame goes through the origin), `Y Axis (1)`.
- Open: the u32 in front of the kind; the parameter item; which copy is which body
  record when a Mirror copies several bodies (the result map would say); the Mirrors
  that made more records than they have selections; kind 0 with the type 8.
- A Mirror brought into a new component with the body it made (`O-ring-bottom` of
  `HapCompass.f3z`: Mirror 132154 stands in the timeline in front of the ComponentFromBodies 31561
  that takes its source away and of 50721 that takes its copy) copies the source as it was
  then; the component equals its stored solid so.

#### RectangularPattern

Class `AE12AD3F` (version 0; a feature): 714 records (stream version 8: 561, 5: 121,
4: 16, 3: 16), 675 in a feature list and 39 unlisted, in 136 files; named `R-Pattern`.
The circular pattern is another class (`11F1A5CE`, 327; below). Samples:
`Mag Connector.f3d` (3 bodies, a spacing), `RGB Matrix` 64×32 (an extent),
the `Storage Bin` files (symmetric), `spool_holder` object 732 (a negative spacing).

- **The record** is laid out as a Mirror's: a zero byte; the attributes; a reference to
  the **definition** `EA0E146E`; one to the result map `8DB90DAE`; in the newest layout
  a u32 0; a u32 count and the references to the **body records of the bodies it
  made**; eight zero bytes; an s16 GUID of zeros; the parts; the name; the common end.
- **The definition** `EA0E146E` (class versions 2 and 3; 697 of the 698 of stream
  versions 4 and later parse to their exact end by this layout, those of stream version
  3 were not parsed):
  - a byte 1; a u32 2;
  - a reference to the **count along the first direction** (an item `A085449A`, the
    parameter's role `countU`); a u32 0; the **count along the second** (`CountV`); five
    zero bytes; class version 3 only: a u32 0 and a u32 `FFFFFFFF`;
  - three f64, **the vector of the second direction** (below);
  - references to the **two distances** (items `D91D429C`, roles `uSpaceDistance` and
    `vSpaceDistance`; lengths in cm, either can be negative; the expressions are numbers,
    names or formulas);
  - **two bytes: symmetric along the first direction, along the second** ((0,0) 598,
    (1,0) 63, (1,1) 29, (0,1) 7);
  - the second count's item again; a reference to **the object of the first direction**
    and one to that of the second or none (class `F2A7590D`, below);
  - a u32 count and references to body records (the bodies a pattern of features or faces
    changes, when it lists any); an entry can be **empty** (`EnderWire-Open-Initial.f3z`
    "Body" 2101: 2 entries, the first empty) or name a body whose record is gone (`Chip --
    Editable.f3z` 3327: object 264);
  - class version 3: **four or eight zero bytes** (stream version 8 has 530 with eight
    and 30 with four; nothing found in front that says which: a reader tries both and
    takes the one that ends at the object's end);
  - a u32 **option** (2: 660, 1: 32, 0: 5; not understood: of the patterns of bodies
    all but 20 have 2) and a u32 **kind**: **2 bodies** (433), **0 faces** (180),
    **1 features** (84); the kind agrees with the holder's type (8, 16, 4) and its
    selections' classes (`9716F783` a body record, `5662F619`, `5A1BF548`);
  - class version 3: a u32 `FFFFFFFF`;
  - **a byte: 1 the distances are extents** (the whole length the copies are spread
    over), **0 spacings** (from one copy to the next);
  - a u32 count and 16-byte entries (u32 instance key, u32 0, u64 an entity id), one
    for each instance but the first; a u32 count and as many references to instance
    objects `AD719C1A`;
  - the first count's item again; a reference to the pattern itself; a reference to the
    **holder of what is patterned** (`2CA5A1CD`, its selections as a Mirror's) or none;
  - a u32 count and the **keys of the suppressed instances** (none: 669; four keys: 27;
    five: 1); the object ends here.
  The key of the instance (i, j), i along the first direction and j along the second,
  both from 0: with s = i + j it is (s + 1)(s + 2)/2 − j.
- **Evidence of the values.** `Mag Connector.f3d`: count 3, distance 0.254, extent byte
  0: the three stored pin bodies stand 2.54 mm apart. `RGB Matrix` 64×32: counts 64 and
  32, distances 15.75 and 7.75, extent byte 1: the stored bodies stand 2.5 mm apart
  (157.5/63, 77.5/31). Symmetric: a grill of 9 × 3 (object 2322, both bytes 1): the
  entries' entity ids rise along the first direction in the order i = 8, 6, 4, 2, 0, 1,
  3, 5, 7 of the places: the copies are made on alternating sides of the source.
  Negative: `spool_holder` object 732 (2 × −26.2 mm), `Micro Class Drone` object 34730
  (12 over −3.8 mm, an extent), `RGB Matrix` object 77789 (2 × 2 over −126.62 and 65).
- **The bodies made** (a pattern of bodies): sources × (instances − 1 − suppressed);
  `MPX` object 130166 (9 × 1) made 16 records from 2 bodies. No byte that joins the
  copies was found.
- **Which record is which copy**: the records stand body by body, for each body **row by
  row of the second direction, and in both directions from the lowest place to the
  highest**, along the direction once turned (not by the instances' keys). By the centres
  of the stored boxes, the step between any two copies: so in 278 of 297 patterns, by key
  in 243, with the second direction fastest in 81. The 19 others hold copies a later
  feature moved or changed (`Engine _ Piston & Crank Shaft v1.f3d` object 2737, `MPX`
  147141, `PrintNC` B1 1506730) or records made anew later.
- **A direction's object** `F2A7590D` (the class of a plane's object; class versions 1
  and 4): two bytes; a u32 kind, **8 a piece of a line** (a point, then end − start)
  or **16 a line** (a point, a unit direction); the point and the vector as six f64;
  sixteen zero bytes; a u32 type (8 an edge, 7 an origin axis, 10 once); class version 4: three f64 −1; a count 1 and
  the selection. An origin axis shows the point (0.175, 0, 0) and the vector
  (2.075, 0, 0): the axis as it is drawn.
- **The definition's vector and the objects** (the patterns with a second count above
  1): with no second object the vector is at right angles to the first object's (76);
  with one it is the second object's direction (about 96) or its opposite (12 to 30;
  the same two objects give either: objects 1474616 and 1475431 of `PrintNC` B1; not
  tied to the sign of the second distance), once the object's numbers are turned (next).
- **The direction's transform**: behind the selection the object names one `2DF7DA30`
  ("The holder's transform"). Its point and vector are in the coordinates of the
  component of the edge or axis named; the transform takes them to those of the pattern's
  component. Read as stored, the second object's direction is along the vector in 32 of 54
  patterns with two directions (`PrintNC` V3.0, `Metalcutter V4.0.39-B1` and others);
  turned, in 52: the 20 more are all of the `PrintNC` family, with the X and Z axes of the
  origin of a component that stands a quarter turn aside, and the vector −Y. Not in 2,
  whose transform is the identity (B1 object 1837077, along an edge). A circular
  pattern's axis names one too: of 73 in 268 files the identity in 68, a shift in 4
  (`Original Filter_Challenge Research_CAD`), a turn in 1 (`munchmobile` `Casing.f3z`).
- **Checked by the stored bodies** (the patterns of bodies with option 2, nothing
  suppressed, whose bodies' boxes are stored without a matrix: 101; the centres of the
  boxes of the bodies made against those of the bodies copied moved by i × step along
  the first direction's object and j × step along the vector, step = the distance, or
  the distance / (count − 1) when it is an extent, a negative one against the
  direction):
  - the copies stand there in 70 (16 with two directions, 31 with one, 22 symmetric
    with a spacing and an odd count, where the copies stand on both sides; 1 of a
    single row), among them `Mag Connector`, `RGB Matrix`, `Storage Bin`,
    `Micro Class Drone`, `CNC-Router v34` and the `PrintNC` files;
  - in 1 they stand against the first object's direction (`DIY_Electronics_Cabinet_v68`
    object 58032: 2 × 2 over 38 and 58 mm, the object the origin's X axis, the copies
    at −38 mm);
  - in 22, all of the `PrintNC` family, they stand along another axis than the first
    object's numbers as stored. Three compared once turned stand along them, sign and
    all (`Metalcutter V4.0.39-B1` object 1507316: 3 × 2, the object the Z axis, turned
    −Y, the copies 2.4 mm apart along −Y; 103379: the Y axis, turned −Z, one row over
    −8.5 mm, the copy at +8.5 mm along Z; 2373010: the X axis, turned Z, the copy along Z);
  - **symmetric with an extent**: the extent is that of each side. `CNC-Router v34`
    object 19770, count 3, 24 mm: the copies stand at −24 and +24 mm; `PrintNC` B1 object
    1506730, 3 over 32 mm: at −32 and +32 mm;
  - **symmetric with an even count**: one copy more on the side the turned direction points
    to, as the keys say (1, 3, 5 ... on that side). `PrintNC-V3.0.f3d` object 1712819, 18 by
    60 mm: 9 copies along −X, 8 along +X, the object the X direction turned to −X;
  - the other 7 were not looked into further; 4 of them stand along the first
    direction but off the places (`Carrot_Patch` object 16667: every copy 0.975 mm
    aside; `CNC-Router v34` object 1473: 1 mm for a spacing of 2), as bodies changed
    by later features would.
  A box says where a body is at the end of the timeline, not after the pattern.
- **Of faces** (kind 0; a circular pattern and a Mirror have the same): the selections are
  `5662F619` with a recipe, `bounded_face_recipe_data` or `face_recipe_data` ("The face a
  selection names"), now and then a `5A1BF548` that names a feature. The operations in the
  tags lead to the features that made the faces ("The operations of a face"): a cut and its
  chamfer (`100um_straight_triangle_grooves v1.f3d` 1282: Extrude 610, Chamfer 1252), a cut
  and its fillet. A face that one extrude made and a later one carried on has a tag of each
  (`Cable_Chain_Mounts_15mm.f3d` 15187: (`18`, 383), (`9`, 385)). `1739 Pizero Large.f3d`
  and `Design 4 v1.f3d` rebuild exactly with those features repeated. A round that lies on a
  later feature's face is one face with it and has a tag of each: face 1308 of Mirror1 (1293)
  in Design 4 has (`1`, 308) of Fillet2 (1063) and (`3`, 310) of the cylinder behind it, and the
  Mirror repeats both. A copy an earlier pattern made keeps the tags of the seed and has the
  pattern's operation beside them, and a later join's when that carried the face on:
  R-Pattern14 of `resolution_test_plate_increasing_feature_size v6.f3d` picks towers whose
  faces have the tags of Extrude21, R-Pattern13, an instance number no feature has, and the
  join on top (Extrude31 to 39); the seed tower's have Extrude21's alone. A face of an imported
  body has only numbers no feature has, or a base feature's.
- **The faces of a pattern** that no feature made: their selections keep no copy (the count of
  copies is 0), yet the component's model blob holds each picked face alone, a root before its
  bodies, with exactly the tags of the recipe's first entry. In 8 of the 12 patterns and
  Mirrors looked at they are the walls and steps of round holes of an imported body: a cylinder
  (`2Z Tram Plate`, object 3401435 of `PrintNC V4 Metalcutter V4.0.39-B1.f3d`), a counterbore of
  two cylinders and the flat step (`X-LinearRail` of `FlangeCutter.f3z`, 84395: radius 3.75 and
  2.25; `1Z 300mm ZPlate`, 1479962), the same with a chamfer cone at its mouth (`Y HGR20`,
  18140). The 4 others: `BottomPlate_Bottomplate v44` of `Full Kit Rev2 Assembly.f3z` (7843), two
  parts of cylinders of radius 5 whose edges are not whole circles; with a face that is no
  wall of a round hole the Mirrors 115682 and 135729 of `MPX_Electronics_Cabinet_v29.f3d`
  and C-Pattern2 (19800) of `ESP32 Time Server enclosure.f3z`.
- **A pattern of faces copies the faces picked, not the feature that made them**: R-Pattern3 of
  `YFrame` (`PrintNC V4 Metalcutter V4.0.39-B1.f3d`, 14 along 60 mm steps) picks one of the holes
  of `Extrude4`, the one of radius 2.117 mm; the stored body has its 14 copies at y 123.5 to
  903.5, and the holes of radius 2.5175 mm of the same cut only where the sketch has them
  (y 25, 105, 922, 939). Written so, the history gives the stored solid. The same with faces
  of other kinds: pattern 15187 of `Cable_Chain_Mounts_15mm.f3d` gives the stored solid with
  the picked faces repeated (6677.88 mm³) and not with the features that made them. The
  picks need not close the pocket: the one of `400x400umx400um_63.5_triangle_microwells v2.f3d`
  leaves out the wells' tip, and the stored copies have it (943.22849 mm³).
- Lead: `YRoller` there lacks 199.10 mm³ at y -62.5: `Extrude9`, a join behind `R-Pattern1`
  that fills two holes 3 mm deep, fills four in the stored body, the pattern's copies too;
  its profile is read with the two regions of the sketch only.
  `XFrame` there gives its three stored solids alone, but not in the design beside the other
  histories (cause not found; its R-Pattern2 repeats a cut with the thread's size).
- **A count that is not whole**: a formula gives 10.5 in `PrintNC-V3.0.f3d` (objects 29969
  and 30014, component `HGR20`); its stored solid has 11, so a half rounds up. Below a half: no sample.
- Open: the option; what says four or eight zero bytes; the definition in stream version 3;
  what an extent spans when symmetric with an even count (the features a pattern selects are read as a circular
  one's, "CircularPattern": `Lego.f3d` and the `Side` and `Front` of `Storage Bin.f3d` rebuild
  exactly so); 55 records whose first references a first survey misread.

#### CircularPattern

Class `11F1A5CE` (version 0; a feature): 327 records (326 in a feature list) in 135 designs;
named `C-Pattern`. All 327 parse to the exact end of their definition by this layout. It shares
the record, the items, the instance objects, the holder and the axis' class with
RectangularPattern, not the definition. Samples: `Caster.f3d` object 976 (a body, six
times), `Exercise12_Rudder/Rudder.f3d` object 506 (a body), `Basic Designs/Design 1 v1.f3d`
object 641 (a cut), `PrintNC V4 Metalcutter V4.0.38.f3d` objects 1475764 and 1507958
(instances left out).

- **The record**: a zero byte; the attributes (0, or 1 and a u32 0); a reference to the
  **definition** `7493A99D`; one to the result map `8DB90DAE`; in the newest layout a u32 0; a
  u32 count and the references to the **body records of the bodies it made**; eight zero
  bytes; an s16 GUID of zeros; the parts; the name; the common end.
- **The definition** `7493A99D` (class version 0):
  - three zero bytes (no sample says what they are: "symmetric" may be one of them, no sample
    is symmetric);
  - a reference to the **angle** (an item `D91D429C`, the parameter's role `TotalAngle`,
    unit deg, the value in radians) and one to the **axis** (`F2A7590D`, below);
  - a u32 count and references to the body records of the bodies a pattern of features
    changes (none for a pattern of bodies; one reference is null in `end effector.f3d` object
    201031 and the two assemblies that hold that design);
  - zero bytes: none in stream versions 3 and 4 and part of 5 (82 records); four in the rest
    of 5 and in part of 8 (146); eight in the rest of 8 (99). Nothing found in front says
    which: a reader takes the one that ends at the object's end;
  - a u32 **option** (0, 1, 2; not understood) and a u32 **kind**: **2 bodies** (124: option 2
    in 111, 1 in 13), **1 features** (186: option 2 in 122, 1 in 38, 0 in 26), **0 faces**
    (17, option 2); in the two later layouts a u32 `FFFFFFFF`;
  - a byte, 1 in all 327 (a lead for "the angle is an extent", as the rectangular
    pattern's byte);
  - a u32 count and 16-byte entries (u32 instance key, u32 0, u64 an entity id), the keys 2,
    3, ...; a u32 count and references to instance objects `AD719C1A`, one more than entries;
  - a reference to the **count** (an item `A085449A`, role `countU`, the original
    included); one to the pattern itself; one to the **holder of what is patterned**
    (`2CA5A1CD`; none once);
  - a u32 count and the **keys of the suppressed instances** (in about 56 patterns: [3, 7] of
    8, [3, 4] of 4, [4, 5] of 18, ...). The object ends here.
- **The count and the keys.** Key 1 is the original, key k stands (k - 1) steps on. In 8
  patterns more keys are listed than the count has instances (count 20 with 99 entries, 102
  with 119, ...; the count is a user parameter in 6): `CNC-Router v34` object 66176 made 19
  bodies for its count 20. So the count holds and the keys past it stay from a larger one.
- **The angle** is positive in all and a full turn in 324: the step is 360/n. The 3 others
  are patterns of features with count 2 and option 1: 95 degrees (object 39183 in
  `C01_2_base_snapshot.f3d` and a member of `Assembly_2.f3z`) and 45 degrees (object 691943 of
  a design in `...Assembly_112926.f3z`). With two instances a spacing and an extent give the
  same place, and nothing else was found to tell them apart.
- **The axis** `F2A7590D` is stored as for a rectangular pattern: two bytes, a u32 8, a point
  and a vector of any length (cm), a u32 type. Types: 9 a circular edge 127, 7 an origin or
  construction axis 109, 6 a cylinder's or cone's face 53, 10 a sketch line 33, 8 a
  straight edge 2, 11 not looked into 3.
- **What is patterned.** Bodies: selections `9716F783`, each naming a body record. Faces:
  `5662F619`. Features: selections `5A1BF548`, each with a name object `90055C05` whose u64
  behind its two lead bytes is **the feature's object id** (as an origin plane is named). The
  186 patterns of features select extrudes only (82), extrudes and fillets (55), one Sweep
  (19), revolves (6), holes (4), `3ADC8F37` (4), none (4), fillets and a revolve (2), a Box
  (2); the rest once each, among them Draft, Combine, Thread, Mirror and `DB2E4EDC`.
- **The bodies made.** Bodies: sources x (count - 1 - suppressed), in all 124 but those with
  keys past the count, which follow the count. Features: 25 of 186 made bodies (a patterned
  step that makes a new body). Faces: none.
- **Order and sense, by the stored boxes** (centres of the boxes of the bodies made against
  those of the body copied, turned about the axis by (k - 1) x 360/n; only steps of a quarter
  turn and copies with a box of the same size can be compared, and a box is that of the end of
  the timeline):
  - every copy where it should be in 20 patterns of bodies, among the copies alone in 13
    more (the source changed later): a positive turn about the vector, and **the body records
    stand body by body, and for each body by rising key**. The sense is told apart
    by those of more than two instances, the order by the two with several bodies;
  - suppressed keys: `Metalcutter V4.0.38` object 1475764 (count 8, keys 2 and 6 left
    out) made copies at 90, 135, 180, 270 and 315 degrees from the source, object 1507958 (3
    and 7 left out) at 45, 135, 180, 225 and 315: the order and the numbering above;
  - in those two, 1259310 and 1481734 (all of the `PrintNC` family, whose patterned body is
    an imported screw and whose axis is a circular edge) the bodies turn about Z of their own
    component where the axis' object says Y or another place: **the axis is in other
    coordinates than the bodies**, as noted for the rectangular pattern, likely those of
    the component that holds the edge. With origin axes and sketch lines of the component
    itself it agrees.
- **Checked by the solid.** `Caster.f3d` `Steel Ball TD` (a body, count 6, about a sketch line)
  rebuilds exactly. `Hexagon Regular Nut DIN EN ISO 4032 - M5` (a member of `New assembly.f3z`; a
  cut, count 6, about the origin's Z axis) built alone gives the stored 189.06 mm3 and
  261.78 mm2.
- Open: the option (0, 1, 2); the byte 1 and the three zero bytes (spacing, symmetric); a part
  of a turn with more than two instances; an axis its transform moves
  ("The direction's transform": no such pattern confirmed by its bodies yet); type 11.


### Other designs (a `.f3z`)

- `Manifest.json` of the `.f3z` is `{"root":"<guid>.f3d"}`: the design to open.
  `DesignDescription.json` holds the graph of the designs with their URNs and names
  (`designObjects`: `relativePath`, `displayName`, `about`, `lineage`); not needed below.
- An occurrence of another design refers to object 3 of that design (its root component)
  with the design's key. All 3885 keys are in the MetaStream's list of other designs, and
  the occurrence's second text is that entry's first GUID.
- The entry's URN leads to the member: it is the `versionUrn` of a design in the referring
  design's `RedirectionsStream.dat` (1033 of 2386 entries; `targetFileName` is the member),
  or one of the `OldVersionUris` in a member's `Properties.dat` (734), or its id is that of a
  `lineageUrn` in the redirections (87). By one of the three, 3883 of the 3885 occurrences
  reach a member of their `.f3z`. 532 entries reach none; all but two of them are entries no
  occurrence uses.
- The other design's bodies are in its own blobs; the referring design holds none for it
  (53 designs have an empty `Breps.BlobParts`).

### Bodies

| Class | GUID | Module |
|---|---|---|
| body | `D3937028-C20C-4E65-B010-94AD418A5C20`, versions 10 to 19 | Body |
| body container | `CD57BC48-50EC-47DC-975A-FB6DEA72F4DA`, version 4 | Body |
| names a `.smbh` | `74CA4562-59F8-4C97-8AD1-F8297C21F9AA` | Body |
| names a `.smb` | `40DCC3F41D-E94F-B3B1-3E95-9B6ABE572C` (written so) | Body |
| box of a body | `702B9CD2-537C-429E-8CC4-22BEEEB98C37` | Scene |
| root `BodiesRoot` | `A2EDAFD4-B122-49CC-AF09-96BE5C57A89D` | Body |

The chain is body object, blob object, container, component:

- A component has two or three **containers** (2 in 1223 designs, 3 in 1068). A container
  ends with a reference to its component (55884 of 55977) and refers to one blob object.
- A **blob object** is: header; `00 00`; in the `.smb` class a reference to an object of
  class `E55D0457-...` (the numbers of the copies it keeps, laid out above: "A base feature's own body"); **u32 count, then (u64 key,
  u64 the id of a body object)**; a reference to its container; `00`; **s16 the member name**
  `BREP.<guid>.smbh` or `.smb` in `Breps.BlobParts` of the same asset folder (empty when the
  container has no blob: 24258 of 55787 in 2336 designs). 55884 of 55964 read to the last byte (80 not, in
  the two designs of stream version 2, read with the reference form of version 3; with the
  plain form the two of design 8 of `out/fusion-extracted/5aa75ed4fac99dc7476a` read, and
  the 78 of `ArduinoUno_AutodeskFusionFile.f3d` have a byte `01` more in front of the first
  reference: not read). Every blob member of the design's folder is named by
  one in 2335 of 2336 designs; the named member exists in all but 6.
- The key is **the identifier of the body in the blob**. In a `.smbh` it is the second
  field of the `body` record: the keys are exactly the identifiers of the blob's bodies in
  3143 of 3199 blobs (a quarter of the corpus); in the other 56 every key is such an
  identifier and the blob holds further bodies. Sample: `Powersports Water Pump
  Assembly.f3d`, `BREP.0957e3de...smbh`, bodies 7, 8, 6, keys 6, 7, 8. In a `.smb` the keys
  are 0 to n-1 (all 19602) and the bodies' identifiers are -1 in 5109 of 5970 blobs; the
  count of keys equals the count of `body` records in 4630, none is listed in 690, they
  differ in 650. Where a `.smb` has identifiers they are not the keys (6 of 6 blobs of a
  twelfth of the corpus have a key that is no identifier).
- **In a `.smb` the keys count the blob's last bodies**: key k is the `body` record k + (the
  blob's bodies - the listed keys), so the k-th when the two counts agree; the bodies a
  blob holds beyond the listed ones come first. Shown by the box each body object stores
  (next point) against the box of the vertices of the body read, on every sixth design of
  the corpus (the blobs of components without a history, the bodies that are closed):
  with as many keys as bodies 1656 of 1671 bodies lie in their box (896 fill it on four
  sides or more), with one body 650 of 675; with more bodies than keys 73 of 73 counted
  from the end and 2 of 66 counted from the start. In all nine such blobs looked at the
  one body more is the first and is not closed (`a3.f3d` of `davinciucberkeley-collab__DBF-VTOL`:
  13 bodies, 12 keys; design 95 of `out/fusion-extracted/fc149a5a7d76ad524c1d`: 2 and 1).
  Blobs with more than one body beyond the keys, or with fewer bodies than keys, were not
  looked at one by one. **In the `.smb` of a component that has a `.smbh` and features
  after a base feature the keys count the last records at the top instead** ("Base
  features": bodies below the top are counted in otherwise). A component with a `.smbh`
  has its bodies there; its `.smb` gives the bodies of its base features as they made
  them.
- A **body object** refers to the container of the blob object that lists it (109330 of
  109343) and to one box object. Of 109683 body objects 109343 are listed by exactly one blob
  object, none by two, 340 by none (23 designs). A body object also refers to another body
  object (a `.smbh` body to a `.smb` body of the same component, which then has the same
  matrix and box; not followed further). The rest of the object is materials and
  appearance (GUIDs, `PrismMaterial-018`); from version 19 its first text is `0_<id>`.
- A **box object** (133 bytes, 261 with a matrix; in stream version 3, where a reference
  carries its class, 213 and 341): header; `00 00`; u32 2; u32 2; a reference to an object of
  class `A9DCF6C1-617C-4F65-8302-C6F3A9EBBC4C`; u32 3; a reference to one of class
  `2343B7AB-A2E0-4C66-8B74-99A05E4C670B` (both Scene; both end with a copy of what follows);
  28 zero bytes; **a byte: 1 = no matrix, 0 = 16 f64 follow, a 4x4 matrix M by rows, its
  translation in the fourth column in centimetres, last row 0 0 0 1** (the occurrence's
  form); **6 f64, the box: maximum x y z, minimum x y z, centimetres**; a byte 1. The empty
  box is maximum = -DBL_MAX, minimum = DBL_MAX (the `.smb` bodies of
  `out/fusion-extracted/040eadeda5f3f45a1708/7.f3d`). 109841 box objects, one not read
  (stream version 2); 12605 hold a matrix, in 439 of 2346 designs. Of the matrices of the
  listed bodies 4774 turn, 2881 only shift, one is not rigid, none mirrors.
- **A body lies where the blob's current model has it. The box and the matrix are what the
  design keeps for its display, and neither is a check of the body's place.** Every listed
  body of the corpus that has a lump and vertices (a component's `.smbh`, else its `.smb`;
  blobs above 150 MB left out: 840 bodies), the box against the box of its vertices:

  | The box object | `.smbh` | `.smb` |
  |---|---|---|
  | no matrix, the box holds the body | 37552 | 19511 |
  | no matrix, the box lies apart | 1332 | 0 |
  | no matrix, the empty box | 56 | 0 |
  | matrix, the box holds M x body | 5838 | 463 |
  | matrix, the box holds (inverse of M) x body | 408 | 318 |
  | matrix, the box holds the body as it is | 167 | 152 |
  | matrix, the box holds none of the three | 310 | 0 |

  So of the 7888 `.smbh` bodies outside their box, 6246 have a box that is the body's moved
  by M or by its inverse. M is not a motion still to apply to the blob's body:
  - **The blob's history holds the motion already.** `hydrogel_seeding_mould_5mm_diameter
    v8.f3d` (`SerioLab__SOL3D`; two bodies, key 2 with M = a turn and a shift of 17.5, 0,
    6 mm): M times the body five steps back in the blob's history is the current body, and
    the box is M times the current body, the motion a second time. On every sixth design
    M moves an earlier state of the body onto a later one for 81 bodies (2 by the inverse);
    895 bodies have one state only and 283 have no two states M apart.
  - **The display scene has the body where the blob has it** ("The display scene" below; 274
    designs have one). Bodies with a matrix whose box lies apart: for 1546 a body of the
    scene is the blob's body as it is (its edges' boxes fill the box of the vertices), for
    134 the scene has one there and one moved by M or its inverse, for 1 only one moved by
    the inverse (key 107 of `out/fusion-extracted/f11ff61387ddd594e9b3/2.f3d`, where the
    scene's body at the blob's place is grouped with edges at the origin), for none only one
    moved by M; 2072 are not matched (hidden, or the edges' boxes are not the vertices').
    With a matrix and the box around the body: 127 as the blob has it, 7 both, 60 not
    matched. No matrix, box apart: 25 as the blob has it, 38 not matched. The control (no
    matrix, the box holds the body): 6835 matched, 5234 not.
  - **The preview image shows it** (`Previews/small.png` against a wireframe of the vertices
    as they are, moved by M and by the inverse): the hydrogel mould (the two parts 2.5 mm
    apart as in the blob, not 20 mm); `out/fusion-extracted/968bf7af111cbf3b6328/14.f3d` (a
    stepper motor of four bodies, compact as in the blob; its boxes are the inverse of M
    times the bodies); designs 105 and 187 of `fc149a5a7d76ad524c1d`; `7.000 HS Shaft.f3d`
    of `VEX-CAD__VEX-CAD-Fusion-360-Library` (lying as in the blob, taking the home view).
  - In the scene the body's transform is the identity; M is there only as f64 in the
    body's node data, beside a box (114 of 178 different matrices of the 243 designs with a
    scene below 12 MB; one is also a scene transform as f32: design 110 of `fc149a5a7d76ad524c1d`).
- **What M is, is half known.** The text `DcMoveFeatureMetaType` is in the stream of 264 of
  the 439 designs with a matrix and of 28 of the 1907 without (`DcPasteBodiesMetaType` 98
  and 25, `DcExternalDerivedFeatureMetaType` 48 and 12): M is the sum of the motions the
  timeline gave the body, kept beside it. It is not always in the blob's history: design
  46 of `out/fusion-extracted/9edd175c9209f8c6817a` (one component, one body, only a base
  feature, one state; the box 131.7 mm apart in y) and the shaft (a Move feature; no state
  of the blob has the turned body). Whether the box is M times the body (most), the
  inverse times it, or the body's own is not told by anything found.
- **The box is not always of the body's shape.** Of the bodies with a matrix whose moved
  body is outside the box too, on every sixth design, 833 have a box of the body's size
  elsewhere, 74 fit a box elsewhere and 10 have another shape (keys 12 and 14 of
  `out/fusion-extracted/09a07846423dc09621de/11.f3d`; key 7 of the shaft). Without a matrix
  the box lies apart for 1332 bodies, not explained: key 3 of
  `be3fb4177f31d1bea2e2/10.f3d` (the box 27 x 9 x 9 mm at the origin, the body 6 x 4 x 27 mm
  elsewhere: a derived body, `DcDerivedBaseFeatureMetaType`), `ee21fb41775594f51cd7/7.f3d`,
  key 45 of `31dcfa06e9a983d63bbc/7.f3d`. The box seldom holds an earlier state of the blob's
  history (10 of 169 on every sixth design; 4 of 1261 with a matrix).
- A blob object also lists bodies that are empty now (no lump: 32; a tool body a combine
  used up, key 13 of `09a07846423dc09621de/11.f3d`), **and bodies that are gone and still
  stored as they last were**: the tools a Combine used up ("Combine"), the bodies a join
  took in whole ("The bodies an extrude or a revolve acts on"), a body RemoveBody
  took away (`Ahmedshaikh77__Fusion-360/Basic Designs/Design 7 v2.f3d`, key 2: "RemoveBody").
- **Name**: a body the user named has the name as s16 near the end, after two references
  and in front of four f32 (`Body1 (Context1)` in the 2026 file). Default names (`Body1`) are
  not stored: `Lego.f3d` holds no text `Body`. Where the number of a default name is, and a
  reader of the name's place, are open. Visibility was not found.
- `BodiesRoot` lists body objects, of either kind of blob; it is absent in 399 designs and
  empty in `Lego.f3d`, so it is not the list of a design's bodies.

**Which bodies are a component's.** By component (those with a named blob):

| `.smbh` lists bodies | `.smb` lists bodies | Components |
|---|---|---|
| yes | yes | 9256 |
| yes | no | 2386 |
| no `.smbh` | yes | 6907 |
| no `.smbh` | no | 507 |
| `.smbh` without a body | either | 5 |

- A component without a history has its bodies in its `.smb`, listed.
- A component with a history has its current bodies in its `.smbh`, listed. The bodies its
  `.smb` lists beside them are other body objects and not copies: of 2969 such components (a
  third of the corpus) the boxes of the two sets are the same in 2049, have nothing in
  common in 594, and overlap in the rest (`Dial Caliper Case.f3d`: the same outline, another
  height; `Device Stand.f3d`: one `.smb` body, two `.smbh` bodies that split it). So they are
  taken for the bodies of an earlier step that the history starts from (a base feature, an
  inserted body), which is the reading, not shown on a file with a known timeline.
- Bodies a blob holds and no blob object lists are not bodies of the design: the three
  tubes and eleven open bodies in the `.smb` of `Lego.f3d` (no key at all), the bodies with
  identifier -1 in a `.smbh`.
- So the rule for an importer: for each component, the bodies its `.smbh` blob object
  lists, or without a `.smbh` those its `.smb` blob object lists, each where the blob has
  it; placed by the chain of occurrences from the root. 15 designs have components of both
  kinds (41 bodies that a choice by design leaves out). `fusion_core::design_blobs` is this
  rule; a component that only removed occurrences place is not in the design ("The timeline").

### Mesh bodies

Triangles brought into a design (an STL, a scan). Surveyed on the files up to 80 MB: 26
designs hold `.paramesh` files, 122 of them, and 113 mesh bodies.

- **Mesh body** `EA90DA22-556C-4C61-89BB-20C2681B7A9D`: fields like a `Body`'s, among them its
  name (`Wheel_x4`, `MeshBody1`). It refers to the feature that made it, to the body
  container `CD57BC48` (which lists it beside the solids), to its box `702B9CD2` and to the
  list below.
- **The mesh bodies of a component** `443807AD-8025-41A3-8A50-5157579C3D78`: header; a
  reference to a `6FC173DC-C7E3-402C-A8C0-891A26DADF8D`; a second header; u32 count and as
  many references to mesh bodies; in some two more lists; the last reference is the component
  `E03784ED` (65 of 65 lists).
- **A list names the meshes the design has**: 107 of the 113 stand in exactly one list. The
  6 in none are those a Convert Mesh `62B85DC3` made a solid of: 6 such features in 5
  designs, each with as many unlisted meshes (`GPS_Bottom_Thingy`, `HapCompass`,
  `TinyEngineer`, `tangletron-3000` 1 each, `Arms_Body v1` 2).
- **Base mesh feature** `99F6967E`: 93, of 1 mesh body (88), 2 (2), 3 (2) or 5 (1). A mesh
  body can stand without one (`decreasing_well_size_50-300 v5`, `ChamberSlideMould_v1 v1`).
- **The older form** (stream version 4): the feature `6050B41C` ("Mesh", class version 1) names its mesh bodies
  `A8D4060F-FDFA-4149-B877-5D651339221E` (none, one or two) and an `493A89BA`, which in both `Shifter_Cover`
  files holds sketches and no mesh. The mesh body starts with its box (six f64), names its maker and has
  its triangles in the stream itself (three bodies of 204519, 636013 and 1640235 bytes in `Orbiter Toolhead Sensor
  Mount v3.f3d`, `kbd67-case-minimalist-v7.f3d` and `VehicleSuspension.f3d`); it stands in `CD57BC48`. The component's list is
  `3978701C-58EC-401A-8D24-A6FF4103DC24`: header, u32 count, the references, last the component. The mesh of the Orbiter and of the
  kbd67 stand in it; those of VehicleSuspension in none: deleted. The triangles are not decoded.
  `TheHelmet.f3z` holds 20 more such bodies, not looked at. That the feature leaves the solids alone is not confirmed on
  a component built without it: the root of the Orbiter, which it alone kept from being read, fails in SolidCraft.
- **The file of a mesh** `A1BAA3F6-4B67-4A0D-BACC-75F38A2230F3` (160 bytes): the s16 name
  `ParaMeshGeometry.<guid>.paramesh`, a member of `ParaMeshGeometry.BlobParts`; 114 objects
  for the 122 files.
- **`.paramesh`**: `89 "UDPMESH" 0d 0a 1a 0a`, u32 2, zeros, u64 0xd4 at 48, then fields with
  GUIDs and the text `fusion_uuid`; the rest looks compressed. Not decoded, so no mesh is
  carried over.

- **Convert Mesh** `62B85DC3` (321 or 322 bytes, 6): header; flags; a reference to `D6FB6F05`;
  u32 FFFFFFFF; at the head's end u32 1 and a reference to the **body record `D26351F0` of the
  solid it made** (its maker is the Convert Mesh), eight 0 bytes, u32 36 and the zero GUID as
  text, as a Form's head ends; u32 2 and references to a `22975A91` and a `1AA9CC7B`, which
  names the mesh body it converted; its name; its state. No copy `C46D3EEB` of the solid is
  named, so no `.smb` keeps it as it was made, unlike a Form's.
- **The solid as it was made is in the `.smbh`**: the model after the step that made its
  `body` record ("The history behind the model"). `Drake 2` of `HapCompass.f3z`: step 2, 1048
  faces, nothing changes it later. `Gripper` of `tangletron-3000.f3z`: step 2 has 830 faces,
  its two DeleteFaces leave 796 and 742. `ForearmLeft` of `TinyEngineer.f3d`: step 8 adds it
  (1368 faces) beside the extruded body. `GPS_Bottom_Thingy.f3d`: the converted body is an
  open one, no solid.

### The display scene

277 designs have `FusionAssetName[Active]/OGS.BlobFolder/OGS/DefaultScene/` with `world`,
`Fusion_mesh_000` and `stream_mesh_000`: what the display drew last. Used here only as a
second witness of where a body is; not decoded beyond this.

- `world` is a tree of nodes with s16 names (`ARenderList`, `GroupNode`, `Component`,
  `Body`, `Faces`, `Face`, `Edges`, `Edge`, `TransformAttribute`, `VisibilityAttribute`,
  `NodeData`, `F360InstanceNode`).
- Each `Edge` and `Face` node holds 6 f64, its box (minimum x y z, maximum x y z,
  centimetres), right in front of the bytes `00 02 00 00 00 04`. They are in the blob's
  coordinates. The `Edge` nodes after one `Edges` are one body (24439 in 274 designs).
- `TransformAttribute`: the s16 name, 4 zero bytes, 16 f32. Around a body it is the
  identity in the shaft sample.
- **The scene holds the placement of the occurrences that are in the design, and of no
  other**: an occurrence's matrix as 16 f32 by columns (translation in centimetres). In
  the 23 designs that have a scene and occurrences their parent does not list, of the
  occurrences with a translation of their own: listed 1705 found and 63 not, not listed 0
  found and 43 not (two more share their matrix with a listed one). Counting the scene's
  `Component`, `Body` or `Edges` names says nothing: they are neither one for each
  occurrence nor one for each component.
- After a body's faces and edges a block named `FusionAssetName` holds as f64 a box and the
  matrix of the body's box object, then an identity.
- `Fusion_mesh_000`: f32 position and normal, 24 bytes a vertex, the blob's coordinates.

### Looked at and ruled out

- The three digits in an object's header are not a version or a type code of the format:
  they are the class's place in this file's class table plus 256, so they differ from file
  to file for the same class.
- The 30 values "like memory addresses" after a `.smb` blob object are the u64 list of the
  `E55D0457-...` object that follows it.
- `ComponentReferenceData.json` (`{}`) and `Manifest.dat` do not name components; no text
  or JSON member of a design lists what is shown.
- An occurrence its parent does not list is not told by its own object: listed and not
  listed ones have the same layout and length, and `ComponentInstancesRoot` names both.
- The occurrence paths and the creation items exist for removed occurrences as for the
  others (a removed one keeps both); only the Remove, the flags and the timeline's list
  tell them apart.
- The transform is not in a separate object: it is in the occurrence, and absent as bytes
  when it is the identity.
- Why a body lies outside the box its body object stores: not the state of the blob's
  history (it is one line, the current model is its newest state, and the box holds an
  earlier state for a handful of bodies); not the blob's `transform` record (the identity
  for the bodies looked at); not the occurrences (0 of 2520 bodies come into their box by
  any chain from the root); not the body's identifier (280 of 1727 misfits where the blob
  holds one body). It is the matrix in the box object ("Bodies").

### Not decoded

Of the history ("The history" has each with its leads): every feature but the extrude's
header and profile, the revolve's header and axis, the fillet and the chamfer; the bytes that say which face of an edge takes a
chamfer's distance when it has two or an angle (the stored solid shows it); an extrude's extents other than one distance and the symmetric one, its
`a` = 3, a profile of faces or of lines that overlap in part; sketch points of class
version 10, splines, ellipses, constraints, dimensions, construction geometry;
of a base feature all but its bodies; joints. The other segments
(`FusionACTSegmentType1`, `FusionBrowserSegmentType1`, `ACT1`) have the same two streams and
were not read. Nothing of Inventor's `container`, `nodes` or `convert` applies.

## Open questions, in the order to answer them

1. Whether the bodies `design_blobs` gives are the design as the user sees it. A body's
   place is the blob's (section 3, "Bodies"); open there: a design with known coordinates
   of a moved body to close it beyond the display scene and five previews; what decides
   whether a box is M times the body, the inverse or neither; the 1332 boxes apart with no
   matrix and the 310 with one that fits no way (derived and pasted bodies first); the 134
   bodies the scene has twice. Open beside it: blobs outside `FusionAssetName[Active]`,
   hidden bodies (`VisibilityAttribute` of the display scene is a lead), what the first f64
   of a `.smbh` counts (section 2).
1a. Whether every `t_spl_sur` face is carried over (the tag `09` is read; three bodies
   are, section 2 at the tag `09`).
2. A reference to compare with: a design whose volume is known (a hand-calculated one, as
   Inventor's `seitenteil`).
3. The design streams, what is left of the structure (section 3 has each with its
   numbers): which occurrences and bodies are in the design as the user sees it
   (visibility; the two exceptions of "The timeline"; the 97 unread occurrences no list names); the fields of a component's
   list of occurrences; a `.smb` with several bodies beyond its keys; a reader for a body's
   name and for a component's name where the backward search fails (447); the occurrences
   of another design in stream versions 2 to 4 (797 occurrences not read); a `BulkStream.dat` above 512 MiB (one design:
   the archive reader's limit). What a joint holds (its kind, limits, offsets) is not decoded ("Entries that make no geometry"),
   nor what the PCB feature `B0EEF272` does in its component.
4. The history ("The history": the feature list, the parameters, a sketch's placement,
   points, lines, circles, arcs, splines and ellipses, an extrude's operation (new body, join, cut), sides,
   direction, start, extents, distance with its sign, the symmetric measure, a revolve's operation,
   angle and axis line, a profile as outlines of
   loops of curve pieces, a fillet's edge sets with their radius and a chamfer's sets
   with their kind and distances, both with their straight and circular edges, are read). **Imported** (parameters, sketches of lines, circles,
   arcs, splines and ellipses, extrudes of one side, two sides or symmetric, by a distance or through all, with their taper angles, from the profile's
   plane or an offset, with a new body, join or cut, fillets of one
   radius and chamfers of one distance on straight and circular edges): 29 of the 49 designs whose features are
   sketches and extrudes only, 14 of the 41 that add only fillets and 6 of the 38 that add chamfers, give exactly the
   stored solids in SolidCraft ("Checked by the solids", under "Extrude", "Fillet" and
   "Chamfer"). The feature kinds beside sketch and
   extrude stop far more designs than anything below (`tools/check_fusion.py`, "What
   blocks the most designs (history)"). What is open, in the order to answer it:
   1. Lines that overlap in part in a profile, the loops that do not chain and the cut
      counts that differ (`BooleanOverlap3Way.f3d`, `BooleanSeparate.f3d`; 1332 of 12203
      profiles), and the 661 curve ids that are not among the sketch's entities.
   2. Sketch points of class version 10 (stream 3; 9 of the 49 designs). Lines and
      circles carry their own coordinates, so a sketch can be written without its
      points; only free points are lost, as a named loss.
   3. A stale profile (design 3 of `33077559a6a90050cd05`) and design 24 of
      `641992bb91ff0366c027` ("Checked by volume"): until explained the check against the
      stored solid is what keeps a wrong history from the user.
   4. Why features in effect follow ones with b2 = 1 in 13 timelines ("Suppressed and
      rolled back").
   5. An extrude to or from an object where "The face a selection names" does not give
      one plane parallel to the sketch (its "Open"), the side an offset from a construction
      plane counts to, and the outline of a profile that is a face. Then what `c`, Q, m0 and
      the lead bytes of class version 8 say, the 77 extrudes whose fields behind t1 do
      not parse, `a` = 3 (`docs/TEST-FILES-WANTED.md`). Of a revolve ("Revolve", "Open"):
      the settings bytes, symmetric and two angles, the axis of a face.
   6. Construction geometry of splines, ellipses and points (the attribute `EntityGenesis`
      and the subclass of point are the leads), what kind 2 of a line or circle is, a profile of curves at several heights
      (`MGB_3.f3z`), a sketch on a
      face (the 6146 sketch features with no plane selection found). Of a spline: its
      first 8 bytes, the f64 behind the `2243F105` reference, the 5 or 1 bytes before
      the curve object, the two flag bytes, the tail; an edge stored with a
      sketch spline's own points. Where the last object of a stream ends when old bytes stand
      behind it ("Entities").
   7. Fillets ("Fillet"): what F = 0 in an edge set is (and where versions 3 to 7 say
      it), selections of class version 1, how a variable radius runs between `MidParams`, which
      edges the kinds of a rule `5E1EC0D0` other than `0, 2` give, a full round between a plane and a cylinder.
   8. Chamfers ("Chamfer"): what B = 0 and L = 0 are, the u32 2 and 3 of the header,
      the third holder, the 13 sets of kind 3
      without an angle item, 45° at a cone or cylinder not square to the other face, the area of design 2 of `641992bb91ff0366c027`.
   9. Holes ("Hole"): how a hole ends at a face that is not square to it (the two tapped
      ones of `TerminalBlock v3` in `FlangeCutter.f3z`: 5.2 mm³ each where through all takes
      6.8 and cuts the pins behind off), b0 and b1, b2 beside a depth, why a
      hole goes through past its depth (the table under "Hole" and the two of
      `oat_guide_scope.f3z` below it), fewer points than picks, the two
      cross members of design 57 of `d1d000b9f9f6258756fb`
      (`docs/TEST-FILES-WANTED.md`).
   10. Constraints and dimensions as rules (a dimension's parameter is known through its
      item), then the next kinds by count: WorkPlane. Of CircularPattern the option, a part of a
      turn, the faces and the axis of another component are open ("CircularPattern").
   11. Designs without a history ("Designs without a history": 477, with 5679 placed
      components; the reader says `no-history` of them, no refusal). Nothing is left to
      read for their bodies. Open: a flag that names the design's type in one place; the
      joint classes of these designs (`E8EF7CAB`, `D1B70467`, ...), when joints are
      looked at; the sketches of these designs (2735), which could be carried over as
      sketches without a feature; why 255 of the designs give no placed component with
      solid bodies.
   12. Leads from outside (a user's designs; none is shown by a sample file, so none is in the
      code): a Draft `F4163A07` of class version 6 (samples: 2 and 5) as version 5 with six bytes
      `00 01 00 00 00 00` in place of the two zero bytes behind the two f64; `86133A9B` and
      `EE0E56E8` as mesh features (tessellate, combine); an extrude of touching profiles that
      makes one body (21 samples have another number of outlines than of bodies made;
      SolidCraft 0.72.1 has no way to ask for it). An edge selection with two copies of which the second is
      not meant: nothing in the bytes tells it, and both are meant in `rocker v10` of
      `entire assembly v5.f3z` (holder 2677, four selections with two edges 25 mm apart each, the
      history exact with all eight). A face an extrude goes to whose copy number is kept under
      another component than the extrude's: `z_joint_lower_x4.f3d` (selection 980, copy 531 under
      component 160, the extrude in 2402). A loop of an ellipse
      (`FF23079A`) and its chord that does not chain: no sample; the open loops here are of more pieces. The bodies a join takes part
      in after a cut has parted one: 8 samples part a body so, none shows a wrong one. Several sets
      of one radius in one fillet: no sample differs by it.
   Ruled out: the plane frame's u and v as the sketch's axes; the owner's table of kinds
   as a count of features; the u64 of `12D00AC0` as a plain marker position; a piece
   record of 36 bytes with three free u32; `a` = 1 as cut and 2 as join (0 of 16 files by
   volume); the gallery's `Boolean*` files for join and cut (new bodies only); one fixed
   meaning of a symmetric distance; `c` as the kind of the first side's extent (it is
   t1); a length stored in an extrude to an object.
5. **Base features whose body SolidCraft calls "needs repair"** (a history stands with one
   where the exact solid is no sounder: MAPPING.md "History", condition 3; a later feature can
   still fail for it). Mostly the blob's own `tvertex-vertex` and `tedge-edge`: the vertex lies off its
   curve by what its record allows, and STEP cannot say so (docs/WORKING-NOTES.md "Reading our
   STEP"). Largest distance of a vertex from its curve in our STEP, beside the tolerance of the
   blob's record (mm):

   | body | off its curve | tolerance in the file |
   |---|---|---|
   | Voron2 core | 1.90e-3 | 1.92e-3 |
   | `BTN_KMR2_4.6X2.8` | 1.40e-3 | 1.42e-3 |
   | `MOLEX_104031-0811` | 2.82e-4 | 2.93e-4 |
   | `4UCONN_18510` | 7.57e-5 | 8.58e-5 (an edge 9.26e-3) |
   | `HDMI_MOLEX_47151-0001` | 8.70e-2 | 8.86e-2 (308 vertices, 250 edges) |
   | `Wheel-Assembly` | 2.98e-3 | 2.99e-3 |
   | `OOM-E03-03` | 9.43e-3 | up to 1.57e-2 |
   | `Motor Hat` | 1.67e-3 | up to 1.05e-2 |

   In `hitbox box v18` the ends lie on their curves; its records allow 1.15e-2 (vertices) and
   9.71e-5 (edges), and SolidCraft names "partially Coincident Edges". Not explained by it:
   - VEX `1x1 Angle`, `3x C-Chan`: an intersection spline (cylinder r 0.8128 with a B-spline
     surface) misses its vertices by 1.02e-4 to 5.26e-4 where their records allow 6.05e-5. The
     first to look at: whether the curve we write is the file's own approximation.
   - The McMaster screw: no tolerant record, ends on their curves, three edges (17, 44, 59) up to
     1.332e-3 off their B-spline faces.
   - `quadruped-v1` baseUp: edges 182 and 203 off their faces, ends off by 1.39e-5 at most
     (records 2.55e-5). `cover-preheat`: no tolerant record, two splines (edges 238, 240) with a
     cusp. `CR1220-2`: a face "near missing seam".

   What follows such a base feature: in the Adafruit parts (`4UCONN`, `BTN_KMR2`, `MOLEX`,
   `CR1220-2`, `HDMI`) nothing, it is the last feature and the extrude before it makes another
   body; in all others a Split, extrudes, fillets, chamfers or Moves.
