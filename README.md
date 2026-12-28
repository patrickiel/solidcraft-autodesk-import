<p align="center">
  <img src="docs/img/icon.svg" alt="Autodesk Import icon: a blue 3D letter A" width="128">
</p>

<h1 align="center">Autodesk Import for SolidCraft</h1>

<p align="center">
  Open Autodesk <b>Fusion</b> and <b>Inventor</b> files in <a href="https://github.com/tangency-labs/solidcraft">SolidCraft</a>.
</p>

<!-- overview: written by tools/record_run.py from the recorded runs and docs/readers.json -->
<p align="center">
  <img src="docs/img/overview.svg" alt="Fusion designs: 47 % fully imported, 36 % shape only, 17 % not yet; Inventor parts: 74 % fully imported, 23 % shape only, 3 % not yet (fully imported by other readers: Dutchman Convert 40 %, cadmpeg 28 %)" width="760">
</p>

Measured on 687 real Fusion designs (run of 28 December 2026) and 16,948 real Inventor parts (run of 27 December 2026) that hold a solid.
Of 8,304 real Inventor assemblies, 71 % open with every part in its place; of the 7,437 that hold a solid, 57 % are fully imported, every part included.
Other Inventor readers, by version and day of the test: Dutchman Convert 0.3.0 (28 November 2026), cadmpeg 0.6.12 (28 November 2026).
[All test runs](docs/RESULTS.md)
<!-- /overview -->

Never a wrong model: every file stores its finished solid, and the plugin checks what it builds
against it. Anything it cannot carry over is listed in the import report.

- **Fusion:** components and bodies in their places, as exact solids. A component whose history
  rebuilds exactly those solids opens with it, editable: sketches, extrudes, revolves, holes,
  fillets, chamfers, shells, patterns, mirrors, splits and more, in the forms read so far.
- **Inventor:** parts with their parameters, sketches and features; assemblies with their parts in
  place. A part that would rebuild differently opens as its exact solid instead.

## Install

1. Download `autodesk-import.zip` from the [latest release](https://github.com/patrickiel/solidcraft-autodesk-import/releases/latest).
2. SolidCraft: **Preferences › Plugins › Install plugin…**, choose the zip, allow reading the
   folder of the file you open.
3. **File › Open** the file.

More in the [user guide](docs/GUIDE.md).

## Roadmap

<!-- roadmap: written by tools/progress.py from docs/roadmap.json -->
<p align="center">
  <a href="docs/ROADMAP.md"><img src="docs/img/roadmap.svg" alt="Roadmap: 1 Inventor parts: done; 2 Inventor assemblies: done; 3 Release pipeline: done; 4 Fusion designs: done; 5 Fusion: more history: 18 of 22 steps; 6 Inventor parts: more exact history: 3 of 8 steps; 7 Inventor parts: more features: 1 of 4 steps; 8 Inventor assemblies: linked parts: next; 9 Inventor drawings: later" width="760"></a>
</p>

Every milestone with its steps: [detailed roadmap](docs/ROADMAP.md).
<!-- /roadmap -->

## Support

The missing pieces (more of Fusion's timeline; Inventor's sweeps, lofts, sheet metal and drawings) take
many hours of paid agent work. Support on Ko-fi pays for the next milestone:

<p align="center">
  <a href="https://ko-fi.com/patrickiel"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Support this project on Ko-fi" height="36"></a>
</p>

A file that does not import well shows what to fix next. Report it in an
[issue](https://github.com/patrickiel/solidcraft-autodesk-import/issues/new/choose); a file that
must stay private goes through the [upload page](https://autodesk-import-upload.oapp.workers.dev)
instead of the issue: only the maintainer sees it ([terms](CONTRIBUTING.md#giving-test-files)).

## How it is made

Both formats are closed and undocumented. AI agents decode them from the bytes of sample files,
with no Autodesk software, code or SDK, write down what they find
([Fusion](docs/fusion/FORMAT.md), [Inventor](docs/inventor/FORMAT.md)) and build the importer from it.

## More

[User guide](docs/GUIDE.md) · [Test results](docs/RESULTS.md) · [Development](docs/DEVELOPMENT.md) ·
[Contributing](CONTRIBUTING.md) · [Provenance](docs/PROVENANCE.md)

Code, tools and tests: [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The
documents in `docs/`: [CC-BY-4.0](docs/LICENSE.md). The test parts in `tests/fixtures/nist/` are
NIST's, in the public domain ([details](tests/fixtures/nist/README.md)). Copyright (c) 2026
Patrick Demichiel.

Not affiliated with or endorsed by Autodesk. Autodesk, Fusion and Inventor are trademarks of Autodesk, Inc.
