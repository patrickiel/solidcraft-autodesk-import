#!/usr/bin/env python3
"""The first feature after which a Fusion history that was read departs from the file.

    python3 tools/fusion_depart.py FILE.f3d|.f3z [--component NAME] [--all] [--out DIR] [--cache DIR]

The importer writes the history it reads although it does not give the stored solids
(`autodesk2sc FILE -o DIR --keep-history`) and the bodies the file keeps of each step of a
component's own history (`--history-steps`; docs/fusion/FORMAT.md "The history behind the
model"). SolidCraft builds each component alone, rolled to one feature after the other, and
measures the bodies; a feature whose bodies are those of no step the file keeps, in their
order, is where the history departs (a step may keep more: bodies used up on the way). A component is looked at when its history did not hold
(--all: every one with a history). Both sides are printed, the file's steps beside ours.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import scdata  # noqa: E402,F401  SolidCraft's data folder is out/sc-data, not the user's


def binary():
    for kind in ("release", "debug"):
        path = ROOT / "target" / kind / "autodesk2sc"
        if path.exists():
            return str(path)
    sys.exit("target/release/autodesk2sc is not built")


def alone(document, component):
    """The design of the component `component` of `document` alone, where its own frame is."""
    features = document["features"]
    kept = [f for f in features if f.get("component", 0) == component]
    own = [dict(c, parent=0) for c in document.get("components", []) if c["id"] == component]
    return {**{k: document[k] for k in ("format", "name", "units", "params", "sheet") if k in document}, "components": own, "features": kept}


def measured(design, steps, work):
    """What SolidCraft measures after each feature id of `steps` of the design `design`."""
    (work / "in.json").write_text(json.dumps(design))
    script = [c for i in steps for c in ({"command": "timeline.roll_to", "params": {"feature": i}}, {"command": "inspect.measure", "params": {}})]
    (work / "roll.json").write_text(json.dumps(script))
    out = subprocess.run(["solidcraft-cli", "run", str(work / "roll.json"), "--in", str(work / "in.json"), "--results", "--allow-errors"], capture_output=True, text=True)
    try:
        answers = json.loads(out.stdout)
    except ValueError:
        return None, out.stderr.strip()
    if isinstance(answers, dict):
        answers = answers["results"]
    return [a["bodies"] for a in answers[1::2]], out.stderr.strip()


def total(bodies):
    """Count, volume, area and box of `bodies`."""
    if not bodies:
        return (0, 0.0, 0.0, None)
    low = [min(b["bbox"]["min"][i] for b in bodies) for i in range(3)]
    high = [max(b["bbox"]["max"][i] for b in bodies) for i in range(3)]
    return (len(bodies), sum(b["volume_mm3"] or 0.0 for b in bodies), sum(b["area_mm2"] for b in bodies), low + high)


def same(a, b):
    near = all(abs(x - y) <= 1e-5 * max(abs(x), abs(y), 1e-9) for x, y in zip(a[1:3], b[1:3]))
    return a[0] == b[0] and near and (a[3] is None or all(abs(x - y) <= 1e-3 for x, y in zip(a[3], b[3])))


def beside(bodies, step):
    """How many bodies the step keeps beside `bodies`, None where one of ours is not in it: the
    file keeps a body a join or a Combine took in to the end."""
    left = list(step)
    for body in bodies:
        found = next((k for k, other in enumerate(left) if same(total([body]), total([other]))), None)
        if found is None:
            return None
        left.pop(found)
    return len(left) if bodies else None


def shown(t):
    box = "" if t[3] is None else " box " + " ".join(f"{x:.6g}" for x in t[3])
    return f"{t[0]} bodies, {t[1]:.9g} mm3, {t[2]:.9g} mm2{box}"


def kept(file, work):
    """The bodies after each step of a `steps-*.json`, None where one is not read."""
    steps = json.loads(file.read_text())
    design = steps["document"]
    unread = {s for s, _ in steps["unread"]}
    out = []
    bodies = {}
    if design["features"]:
        # every body measured where it is made: the imports stand beside each other
        answers, _ = measured(design, [design["features"][-1]["id"]], work)
        if not answers:
            return None, unread
        # an import of several solids gives each a name of its own: "13.9", "13.9 (2)"
        for body in answers[0]:
            bodies.setdefault(int(body["name"].split(".")[0]), []).append(body)
    for step in range(1, steps["steps"] + 1):
        out.append(bodies.get(step, []))
    return out, unread


def compare(document, component, file, work):
    design = alone(document, component)
    features = design["features"]
    ours, words = measured(design, [f["id"] for f in features], work)
    if ours is None:
        return print(f"  not rolled: {words[:300]}")
    steps, unread = kept(file, work) if file else (None, set())
    if words:
        print("  SolidCraft: " + "; ".join(l.strip() for l in words.splitlines()[1:])[:400])
    if steps is None:
        print("  the file's steps are not measured")
        steps = []
    at, before, departed = 0, None, False
    for feature, bodies in zip(features, ours):
        now = total(bodies)
        if feature["name"].endswith(" (tool)"):
            continue
        if feature["type"] == "sketch" or (now == before and not departed):
            if feature["type"] != "sketch":
                print(f"  =        {feature['name']} ({feature['type']}): changes nothing")
            continue
        before = now
        found = next((i for i in range(at, len(steps)) if same(now, total(steps[i]))), None)
        more = 0
        if found is None:
            found = next((i for i in range(at, len(steps)) if beside(bodies, steps[i])), None)
            more = beside(bodies, steps[found]) if found is not None else 0
        what = f"{feature['name']} ({feature['type']} {feature.get('operation', '')})"
        if found is not None:
            print(f"  step {found + 1:<3} {what}" + (f", the file keeps {more} more" if more else ""))
            at = found + 1
        elif not departed:
            departed = True
            print(f"  DEPARTS  {what}: {shown(now)}")
        else:
            print(f"           {what}: {shown(now)}")
    if departed or at < len(steps):
        for i in range(max(at - 1, 0), min(at + 8, len(steps))):
            print(f"    file, step {i + 1}{' (partly read)' if i + 1 in unread else ''}: {shown(total(steps[i]))}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("file", type=Path)
    parser.add_argument("--component")
    parser.add_argument("--all", action="store_true")
    parser.add_argument("--out", type=Path, default=ROOT / "out" / "fusion" / "depart")
    parser.add_argument("--cache")
    args = parser.parse_args()
    work = args.out / args.file.stem
    work.mkdir(parents=True, exist_ok=True)
    for old in work.glob("steps-*.json"):
        old.unlink()
    cache = ["--cache", args.cache] if args.cache else []
    subprocess.run([binary(), str(args.file), "-o", str(work), "--keep-history", "--check-only", *cache], check=True, stdout=subprocess.DEVNULL)
    subprocess.run([binary(), str(args.file), "-o", str(work), "--history-steps"], check=True, stdout=subprocess.DEVNULL)
    report = json.loads((work / f"{args.file.stem}.report.json").read_text())
    history = work / f"{args.file.stem}.history.json"
    if not history.exists():
        return print("no history was read")
    document = json.loads(history.read_text())
    files = {}
    for path in work.glob("steps-*.json"):
        # one without a name is `Component` in the report
        files.setdefault(json.loads(path.read_text())["component"] or "Component", []).append(path)
    for one in report["history"]["components"]:
        if args.component and one["name"] != args.component:
            continue
        if all(f["type"] == "import" for f in document["features"] if f.get("component", 0) == one["component"]):
            continue
        if not one.get("reason") and not args.all:
            continue
        print(f"{one['name']}: {one.get('reason') or one['outcome']}: {one.get('what') or one.get('message') or ''}"[:300])
        stem = files.get(one["name"]) or (list(files.values())[0] if len(files) == 1 else [])
        compare(document, one["component"], stem[0] if len(stem) == 1 else None, work)


if __name__ == "__main__":
    main()
