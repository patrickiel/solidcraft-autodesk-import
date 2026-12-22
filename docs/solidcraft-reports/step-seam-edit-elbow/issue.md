# STEP import: a bent pipe with a branch loses its torus face ("the imported face's seam edit left a trim crossing the base period") when its end circles start at the outside of the bend

> Written with help from an AI coding agent while building an Inventor importer for SolidCraft. Every file below was made by us (no third-party data) and run on the version named.

- SolidCraft: `solidcraft-cli 0.68.0`
- OS: Ubuntu 26.04, x86-64
- Run headless with `solidcraft-cli eval FILE`
- Kind: bug, STEP import
- Files: `elbow.step` (fails), `elbow-reads-right.step` (the same solid)

## The geometry

A quarter of a torus (bend radius 10, pipe radius 6) with two flat ends, and a round branch of
radius 3 that enters it at the outside of the bend. Five faces: the torus face (two end circles
and the branch's curve as its loops), two flat ends, the branch's cylinder and its flat end.

The two files hold the same solid. The only difference is the place on each end circle where its
one vertex sits, and so where the circle starts: at the outside of the bend in `elbow.step`, a
quarter turn further in `elbow-reads-right.step`.

## What happens

| File | End circles start | Expected | SolidCraft reads |
|---|---|---|---|
| `elbow.step` | at the outside of the bend | closed, 5 faces, 2000.379 mm³ | open, 4 faces, volume 0 |
| `elbow-reads-right.step` | a quarter turn further | closed, 5 faces, 2000.379 mm³ | closed, 5 faces, 2000.37904 mm³ |

The remark for `elbow.step`:

> solid 'elbow': 1 seam edges added to faces that wind around their surface; solid 'elbow': imported as surfaces: topology::face::p1: stage_failed: the imported face's seam edit left a trim crossing the base period, though the seam classification split its boundary; solid 'elbow': left out: face #251: ...

Without the branch the same elbow reads right with its circles starting at the outside too.

A larger solid of the same kind (93 faces) is refused whole with the same message ("STEP import: no
bodies"), though each of its faces reads alone. We have no file of our own for that form.

## Steps

`solidcraft-cli eval elbow.step`, then `solidcraft-cli eval elbow-reads-right.step`.

## Expected

Where a closed edge starts does not change the solid: both files give the closed body.

## Related

#29635, #21379 and #29256 (closed) had the same message for other shapes; this file still fails on
0.68.0.
