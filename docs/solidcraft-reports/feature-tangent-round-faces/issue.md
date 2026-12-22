# Assembly constraint "tangent" for two round faces

Already asked: our comments of 2026-11-24 and 2026-11-26 on #6061 (open). File nothing new; what
0.68.0 does is new and fits there as a short comment.

> Written with help from an AI coding agent while building an Inventor importer for SolidCraft. Every file below was made by us (no third-party data) and run on the version named.

- SolidCraft: `solidcraft-cli 0.68.0`
- OS: Ubuntu 26.04, x86-64
- Run headless with `solidcraft-cli run tangent.json --in two-pins.json --results`
- Kind: feature request
- Files: `two-pins.json` (two pins of radius 5 and length 30, their axes 10 mm apart, so they touch along a line), `tangent.json` (the command)

## What happens

`assembly.constraint.create {type: "tangent"}` between the walls of the two pins is refused, whether
the walls are given as `face` or as `circle`:

> tangent needs a planar face and a round face

(0.49.1 accepted two `face` walls and made a joint that was not a tangent; that is gone.)

## Expected

`tangent` for two cylinders with parallel axes: from outside the axes are r1 + r2 + gap apart, from
inside |r1 - r2| +/- gap. Then cones, spheres and tori, with planes and with each other.

## Why it matters

Of 1,189 tangent constraints in our collection of real assemblies, 120 are cylinder on cylinder, 35
cone on cone, 46 with a torus and 18 with a sphere. An importer must leave them out.
