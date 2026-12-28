# The release round: one release per SolidCraft version

Every new SolidCraft version gets a release of the plugin, the batch scripts, the mapping page
and the command-line importer, with notes that say which SolidCraft version they were verified
for (owner's instruction, 2026-11-27). `publish` holds while the repository is private or the workflow `Plugin` is off.

The project runs a SolidCraft of its own, not the app installed on the machine: `python3
tools/release.py fetch [VERSION]` takes a release's Linux package from SolidCraft's GitHub
releases (the newest that is no prerelease; its size and checksum are checked), unpacks it into
`out/solidcraft/VERSION/` of the main checkout and points `out/solidcraft/current` at it.
`tools/scdata.py` puts that copy first in `PATH` for every tool, a session's start does the
same for the session's own commands, and `python3 tools/release.py status` says which
SolidCraft is in use and from where. The copy in use before stays (`fetch VERSION` goes back to
it, with no network), older ones are deleted. `fetch` refuses while a check or the tests run,
and a new version is about 190 MB to download, 540 MB unpacked (half a minute here).

`python3 tools/release.py status --hook` prints a line only when something is to be done: a
newer SolidCraft is out and the weekly move to it is due (`CLAUDE.md` "Rules" names the
evening), the SolidCraft in use is not the supported one or is not verified yet, or a verified
version waits to be released. A session's start runs it (`.claude/settings.json`), the agent
after each finished task. That line starts the round, before other work; a round under way is
finished first. A move is held while an item of `docs/STATUS.md` "Waiting for the owner" names
the newer version ("SolidCraft 0.69.1") and says held: the hook is silent on it, `status` says
so and `fetch` refuses it, until the item leaves the list.

## The round

1. **Move to the new version.** `python3 tools/release.py fetch`. Read SolidCraft's release
   notes and `solidcraft-cli plugin check out/autodesk-import.zip`; note what changed for this
   project in `docs/WORKING-NOTES.md` ("SolidCraft X against Y"); move the design document
   format, the WIT and the capabilities when they changed, with no code kept for the old
   version; update the line "Only the newest SolidCraft release is supported (X since DATE:
   ...)" in `CLAUDE.md` (`tools/release.py` reads the version and what follows the colon from
   it). Commit.
2. **Fix what breaks.** `cargo test`, `python3 tools/run_tests.py`; then a quick look with
   `python3 tools/corpus.py run --percent 5 --jobs 6 --out DIR` (without `--out` the sample's
   report takes the place of the last full one, which the full run compares with to name its
   new timeouts). One topic per commit, as in any round.
3. **Full run**, recorded: `python3 tools/corpus.py run --no-assemblies --jobs 6`, then
   `--only-assemblies --jobs 4` (in the background, detached from the session with `setsid
   nohup`, or it ends with the session; one run, no timeout pass). With a cold cache six
   assemblies at once reach the 14 GB cap; `-p OOMPolicy=continue` on the scope makes a kill
   cost one file and not the run. On a new SolidCraft version every answer is asked again and files
   run out of time that had a result before: when the run lists new timeouts, `python3
   tools/corpus.py run --only-new-timeouts --jobs 2` starts those once more (in a capped scope
   as every run; the files kept from the runs before stay kept). Fusion's full run is its own:
   `python3 tools/corpus.py run --system fusion --plugin --jobs 2 --timeout 900` (the largest
   designs need 450 to 800 s through the plugin; at the default 300 s they would be kept as
   timeouts though the plugin imports them). Then `python3
   tools/record_run.py "SolidCraft X: ..."` (the row records the SolidCraft version of the run
   and the new timeouts that are left), `docs/STATUS.md` replaced, all committed. When a count
   fell against the last release for another reason, fix it and run again, or know why.
4. **Verify**: `python3 tools/release.py verify` on main with a clean tree and no run in progress.
   It refuses when the last recorded run, or Fusion's (`docs/results-fusion.json`), is not on the
   SolidCraft in use, when code changed since that run (docs and tools may change), or when parts
   exact, within tolerance, distinct exact or assemblies exact fell against the last verified
   version (`--accept-drop "why"` puts the reason in the notes). In the round that moves to a new
   SolidCraft version a count that fell by no more than its files among the run's new timeouts
   is no fall, and the notes name those files (a file of an upload that is for testing only is
   counted there, not named). Three cases are left to `--accept-drop`, which names them: a file
   whose process a signal ended (it did not run out of time), an assembly whose time went to one
   part's measure alone (its second start does not measure that part again and ends ASSEMBLY
   INCOMPLETE), and a second full run in the same round (it keeps the first one's timeouts and
   no longer lists them as new). Then it sets the next
   version (the first release keeps 0.1.0; a new SolidCraft version takes the next minor,
   another release on the same one the next patch) in
   `autodesk-import/plugin.json` and `Cargo.toml`, runs the fast tests, builds the zip and `autodesk2sc`,
   runs `plugin check`, installs the zip headless in a plugins folder of its own and imports
   `verbinder.ipt` and `seitenteil.ipt` through the plugin, through `batch/batch-import.sh` and
   through `autodesk2sc`, each to its hand-calculated volume. It writes `docs/releases/vX.md` (the
   notes) and the entry in `docs/releases.json`, and commits them (`release(plugin): X, verified
   for SolidCraft Y`).
5. **Publish**: `python3 tools/release.py publish`. The agent decides itself that the round is
   finished and publishes without asking (owner's instruction, 2026-11-27, for the time after the
   repository is public); `verify` passing is the bar. Held while the repository is private or the
   workflow is off (it says so and changes nothing). Otherwise it tags `vX` on the commit of step 4,
   pushes main and the tag, and the workflow's job `release` builds the zip, the batch scripts, the
   mapping page and `autodesk2sc` for Linux, Windows and macOS, checks that the tag matches the
   manifest, and makes the GitHub release with the notes. Watch it with `gh run watch`.
   A macOS job "cancelled" after 15 minutes without a step found no free machine ("not acquired by
   Runner") and holds the release back: `gh run rerun ID --failed` starts it alone.
6. **SolidCraft Workshop**: the plugin is listed on https://workshop.solidcraft.io from
   `solidcraft-workshop.json` at the repository's root (rules:
   https://workshop.solidcraft.io/docs/publishing.md). `verify` sets its `version` to the
   release's and its `min_app_version` to the supported SolidCraft, so the Workshop lists each
   GitHub release by itself within about 30 minutes. Its `permissions` must be the plugin's
   (`tests/test_release.py` checks). A change to the listing's page (summary, tags, cover) on
   `main` without a release needs the owner's **Refresh from GitHub** on the item page; listing
   needs a signed-in person, there is no token API.

Only the newest verified version is released: one verified for an older SolidCraft that was never
published is superseded (SolidCraft supports one version; so does this project).
