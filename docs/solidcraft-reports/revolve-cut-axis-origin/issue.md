# A revolved cut is refused or built depending on where along its axis the axis origin lies

> Written with help from an AI coding agent while building an Inventor importer for SolidCraft. Every file below was made by us (no third-party data) and run on the version named.

- SolidCraft: `solidcraft-cli 0.68.0`
- OS: Ubuntu 26.04, x86-64
- Run headless with `solidcraft-cli eval FILE`
- Kind: bug, Boolean
- Files: `prism.json` (refused), `prism-axis-at-origin.json` (the same cut, builds)

## The geometry

A hexagonal prism, 16 mm across its flats and 12 mm long, its axis along X. A triangle turned a full
turn about X cuts the six corners of one end at 30°, as on a nut. The cone meets the end face in the
circle that touches the six flats.

The two designs differ in one number: the origin of the revolve's axis, a point on the same line, is
x = 50 in `prism.json` and x = 0 in the other.

## What happens

| File | Axis origin | Expected | SolidCraft |
|---|---|---|---|
| `prism.json` | (50, 0, 0) | 2655.984 mm³ | the cut fails |
| `prism-axis-at-origin.json` | (0, 0, 0) | 2655.984 mm³ | 2655.98371 mm³ |

> SMLib boolean: operation: solidcore: SmApiBoolean: boolean::merge::p2::make_faceuse: stage_failed: merging the other operand into the primary failed: the vertex related to the other edge use's vertex is not an end of the primary edge, though that edge was made or related between the vertices related to the other edge's ends

With the origin at x = -50 it fails with the same words; at 100 and -100 with "the result of two solids keeps
faces that bound ...". Prisms of 19, 20 and 24 mm across the flats build with each of these origins.

An axis picked as a sketch line has its origin at that line, so a user cannot see or choose it.

## Steps

`solidcraft-cli eval prism.json`, then `solidcraft-cli eval prism-axis-at-origin.json`.

## Expected

The same solid from both.

## Related

#24776 and #21194 (open) have the same stage failing where parts of two solids lie within about
1e-9 to 2e-5 mm of each other; their shapes are others. No issue was found for the axis origin.
