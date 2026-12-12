"""SolidCraft's data folder for this project's own runs.

SolidCraft keeps converted STEP imports and a copy of every opened design in
`$XDG_DATA_HOME/solidcraft/imports`. That folder is the user's, shared with the app; a run of
ours fills it with thousands of files. Importing this module points SolidCraft at
`out/sc-data` instead, unless the caller set `XDG_DATA_HOME` itself.
"""
import os
from pathlib import Path

os.environ.setdefault("XDG_DATA_HOME", str(Path(__file__).resolve().parent.parent / "out" / "sc-data"))
Path(os.environ["XDG_DATA_HOME"]).mkdir(parents=True, exist_ok=True)
