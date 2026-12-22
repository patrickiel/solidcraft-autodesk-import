"""SolidCraft for this project's own runs: where it keeps its data, and which program it is.

SolidCraft keeps converted STEP imports and a copy of every opened design in
`$XDG_DATA_HOME/solidcraft/imports`. That folder is the user's, shared with the app; a run of
ours fills it with thousands of files. Importing this module points SolidCraft at
`out/sc-data` instead, unless the caller set `XDG_DATA_HOME` itself.

It also puts the project's own copy of SolidCraft first in `PATH`: `tools/release.py fetch`
unpacks a release into `out/solidcraft/VERSION/` of the main checkout and points
`out/solidcraft/current` at it. Every tool that imports this module, and all it starts
(`solidcraft-cli` is called by name everywhere), then runs that copy and not the app installed
on the machine. While no copy is fetched the folder is not there and the installed program is
found as before.

Run as a script it prints the same change of `PATH` as one line of shell, for a session's own
commands (`.claude/settings.json`, the SessionStart hook writes it to `$CLAUDE_ENV_FILE`).
"""
import os, shlex
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# a worktree (.claude/worktrees/NAME) runs the main checkout's copy: one SolidCraft for the project
MAIN = Path(str(ROOT).split(os.sep + os.path.join(".claude", "worktrees") + os.sep)[0])
COPIES = MAIN / "out" / "solidcraft"
BIN = COPIES / "current" / "usr" / "bin"

os.environ.setdefault("XDG_DATA_HOME", str(ROOT / "out" / "sc-data"))
Path(os.environ["XDG_DATA_HOME"]).mkdir(parents=True, exist_ok=True)
IN_SHELL = str(BIN) in os.environ.get("PATH", "").split(os.pathsep)      # the caller's shell has it already
if not IN_SHELL: os.environ["PATH"] = str(BIN) + os.pathsep + os.environ.get("PATH", "")

if __name__ == "__main__":      # said again at each start of a session, so it must change PATH only once
    print('_sc=%s; case ":$PATH:" in *":$_sc:"*) ;; *) export PATH="$_sc:$PATH" ;; esac; unset _sc' % shlex.quote(str(BIN)))
