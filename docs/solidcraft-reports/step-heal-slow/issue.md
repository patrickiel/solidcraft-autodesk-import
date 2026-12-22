# STEP import: the repair of a few loose edges takes many times as long as the read, and grows with the rest of the solid

> Written with help from an AI coding agent while building an Inventor importer for SolidCraft. Every file below was made by us (no third-party data) and run on the version named.

- SolidCraft: `solidcraft-cli 0.68.0`
- OS: Ubuntu 26.04, x86-64
- Run headless with `solidcraft-cli eval FILE`
- Kind: performance, STEP import
- Files: `bar.step` (slow), `bar-reads-fast.step` (nearly the same solid)

## The geometry

A round bar of radius 5 standing on a prism; the edge between them is 180 short arcs. Inside it is
a closed hollow of the same shape, radius 2, with 48 short edges. In `bar-reads-fast.step` those 48 are
all arcs, exact. In `bar.step` every second one is a straight chord, which leaves the cylinder by up
to 0.0043 mm. So 24 edges of the hollow are loose; the outer shell is the same and exact in both.

## What happens

| File | Time | Of it `import step.heal` | Of it `import step.read_solid` | Result |
|---|---|---|---|---|
| `bar.step` | 17 to 20 s | 16.5 to 19.4 s | 0.2 s | closed, 438 faces, 599.41267 mm³ (right) |
| `bar-reads-fast.step` | 0.4 s | not run | 0.1 s | closed, 462 faces, 599.41267 mm³ (right) |

The remark for `bar.step`:

> 24 edges lie off their faces' surfaces by more than 0.00001 mm: their tolerances are the gaps they have (up to 1.285e-2 mm); healed SMLib's check failures: tolerances tightened on 24 edges and 48 vertices (nothing moved more than 0.00e0 mm; no tolerance raised); SMLib's check fails 0 tests, was 72

The repair's work is small, but its time grows with the outer shell, which needs no repair. The same
hollow in a bar with 45, 90, 180 and 360 arcs: 12.0, 18.4, 19.4 and 34.1 s.

A real solid of this kind (1,571 outer faces with hundreds of loose edges, and a hollow of 48 faces) was
not read within 900 s, on one core, with memory steady at about 330 MB. Its outer shell alone
reads in 18 s and its hollow alone in 0.8 s. With the hollow replaced by an exact one, the whole
reads in 16 s. We take that to be this repair; the import never ended, so its own profile was not
seen.

## Steps

`solidcraft-cli eval bar.step --profile`, then the same with `bar-reads-fast.step`. A file read once is kept:
to time it again, add an empty line at its end.

## Expected

The repair takes a time that goes with the edges it repairs, or the import stops it after a
limit and gives the solid with the remark "needs repair".
