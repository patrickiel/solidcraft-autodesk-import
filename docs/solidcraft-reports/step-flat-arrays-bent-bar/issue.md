# STEP import: "pcurves failed ... invalid B-rep record: flat arrays" for an exact swept surface, decided by the last digit of its numbers

> Written with help from an AI coding agent while building an Inventor importer for SolidCraft. Every file below was made by us (no third-party data) and run on the version named.

- SolidCraft: `solidcraft-cli 0.68.0`
- OS: Ubuntu 26.04, x86-64
- Run headless with `solidcraft-cli eval FILE`
- Kind: bug, STEP import
- Files: `bar.step` (fails), `bar-weights-one-digit-less.step` and `bar-points-rounded.step` (the same solid, read right)

## The geometry

A round bar of radius 0.5 bent by 120° about an axis, with two flat ends that are not square to the
bend. Its wall is one rational B-spline surface of degree 2 x 2, closed around the bar: a circle
turned about an axis outside it, exact. Three faces.

## What happens

| File | Difference | Expected | SolidCraft reads |
|---|---|---|---|
| `bar.step` | weights and points as computed in double precision | closed, 3 faces, 4.184676 mm³ | open, 2 faces, volume 0 |
| `bar-weights-one-digit-less.step` | some weights one unit in the last place lower (0.7071067811865475 for ...476) | the same | closed, 3 faces, 4.184676412065 mm³ |
| `bar-points-rounded.step` | control points rounded to 12 decimals | the same | closed, 3 faces, 4.184676412064 mm³ |

The remark for `bar.step`:

> solid 'bar': imported as surfaces: pcurves failed on 1 of 3 faces; first: face #183: SMLib pcurves: invalid B-rep record: flat arrays

The files differ by less than 1e-12 mm, so the fault is one of rounding. It is not a rare
one: of 901 bars of this kind with random sizes, about 800 fail. Of more than 1,900 bars whose
ends are square to the bend none fails.

## Steps

`solidcraft-cli eval` on each of the three files.

## Expected

The closed bar from all three.

## Related

#27284 (open) names a likely cause: an angle that rounding puts just over a full turn is not
brought back before it is checked. #16525 (open) has the same message; #17929 (closed) had it for tori.
