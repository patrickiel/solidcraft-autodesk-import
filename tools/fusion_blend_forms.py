#!/usr/bin/env python3
"""A fillet of a Fusion history that SolidCraft refuses, asked for in every other form it has.

    python3 tools/fusion_blend_forms.py FILE.f3d|.f3z [--feature NAME] [--component NAME]
        [--unchained NAME] [--out DIR] [--timeout S]

The importer writes the history it reads although SolidCraft refuses it (`--keep-history`). The
component of the first fillet refused as "larger than the faces beside its edges allow" (or of
--feature) is cut off in front of that fillet, and the same constant-radius blend is asked for:
  edges, edges alone      the picks with and without their tangent chains, as the importer writes them
  each edge               each pick as a fillet of its own, one after another
  overflow, turn          the picks alone with each word for a far edge and for a corner
  between faces           each pair of faces beside a picked edge (`between_faces`)
  borders of faces        `faces`, where the picks and their chains are the whole border of faces
  full round              `type: full_round`, where two parallel picks lie 2 r apart on a flat face
  each pair alone         each pair of faces on the body before the fillet, beside the same edges by points
  variable, spline        the same radius at both ends of each pick, SolidCraft's other solver
A form that builds is measured and compared with the file's step behind the one our body before
the fillet equals, and with the stored solids where the fillet is the last feature. For a new
SolidCraft version: what was found is in docs/fusion/REFUSALS.md "Asked for by its faces".
"""
import argparse
import json
import math
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import fusion_depart as depart  # noqa: E402  (SolidCraft's data folder and program too)

REFUSED = "the fillet is larger than the faces"


def run(design, script, work, timeout):
    """What SolidCraft answers to `script` on `design`: (results, None) or (None, its words)."""
    (work / "in.json").write_text(json.dumps(design))
    (work / "ask.json").write_text(json.dumps(script))
    try:
        out = subprocess.run(["solidcraft-cli", "run", str(work / "ask.json"), "--in", str(work / "in.json"), "--results"],
                             capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None, f"no answer in {timeout} s"
    try:
        answers = json.loads(out.stdout)
    except ValueError:
        return None, " ".join(out.stderr.split()) or f"exit {out.returncode}"
    if isinstance(answers, dict):
        if answers.get("error"):
            return None, answers["error"]["error"]
        answers = answers["results"]
    if out.returncode:
        return None, " ".join(out.stderr.split())
    return answers, None


def sub(a, b): return [x - y for x, y in zip(a, b)]
def dot(a, b): return sum(x * y for x, y in zip(a, b))
def size(a): return math.sqrt(dot(a, a))
def cross(a, b): return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def off(edge, p):
    """How far `p` lies off `edge`, taken as a line or an arc through its three points."""
    a, m, b = edge["start"], edge["mid"], edge["end"]
    near = min(size(sub(p, q)) for q in (a, m, b) if q)
    if not a or not b:
        return near
    ab = sub(b, a)
    if size(ab) < 1e-7:      # a closed circle: its plane is not told
        centre = [(x + y) / 2 for x, y in zip(a, m)]
        return min(near, abs(size(sub(p, centre)) - size(sub(a, centre))) + 1e-4)
    if abs(size(ab) - edge["length"]) < 1e-6 * max(1, edge["length"]):
        t = min(1, max(0, dot(sub(p, a), ab) / dot(ab, ab)))
        return min(near, size(sub(p, [x + t * y for x, y in zip(a, ab)])))
    u, v = sub(m, a), ab
    n = cross(u, v)
    if size(n) < 1e-9:
        return near
    k = [(dot(u, u) * x + dot(v, v) * y) / (2 * dot(n, n)) for x, y in zip(cross(v, n), cross(n, u))]
    centre = [x + y for x, y in zip(a, k)]
    away = abs(size(sub(p, centre)) - size(k)) + abs(dot(sub(p, a), n)) / size(n)
    return min(near, away) if min(size(sub(p, a)), size(sub(p, b))) <= size(ab) * 2 else near


def beside(edge, faces):
    """The names of the two faces beside `edge`, None where one is not told. A face's own name
    may hold a `|` in brackets; a repeated edge has its number at the end."""
    names, depth, last = [""], 0, 0
    for c in edge["name"] or "":
        depth += (c in "([") - (c in ")]")
        if c == "|" and depth == 0:
            names.append("")
        else:
            names[-1] += c
    names = [n if n in faces else re.sub(r"(~\d+| ?\(\d+\))$", "", n) for n in names]
    return names if len(names) == 2 and all(n in faces for n in names) else None


def straight(edge):
    return edge["start"] and edge["end"] and abs(size(sub(edge["end"], edge["start"])) - edge["length"]) < 1e-6


def picked(before, picks, name, work, timeout):
    """The bodies' edges and faces before the fillet: the body, its picked edges, its faces by name."""
    bodies, words = run(before, [{"command": "inspect.measure", "params": {}}], work, timeout)
    if words:
        return None, words
    bodies = bodies[0]["bodies"]
    names = [name] if name else [b["name"] for b in bodies]
    asked = [{"command": c, "params": {"body": n}} for n in names for c in ("model.edges", "model.faces")]
    answers, words = run(before, asked, work, timeout)
    if words:
        return None, words
    best = None
    for n, edges, faces in zip(names, answers[0::2], answers[1::2]):
        near = [min(edges["edges"], key=lambda e: off(e, p)) for p in picks]
        far = max(off(e, p) for e, p in zip(near, picks))
        if best is None or far < best[0]:
            best = (far, n, near, {f["name"]: f for f in faces["faces"]}, edges["edges"])
    return (bodies, *best), None


def forms(picks, near, faces, edges, radius, r, body):
    """Each form as the commands that ask for it: name, commands or None, why not."""
    base = {"body": body, "radius": radius}
    fillet = lambda **more: {"command": "solid.fillet", "params": {**base, **more}}  # noqa: E731
    yield "edges", [fillet(edges=picks, turn="mitre", overflow="roll_past")], ""
    alone = {"edges": picks, "tangent_chain": False}
    yield "edges alone", [fillet(**alone, turn="mitre", overflow="roll_past")], ""
    yield "each edge", [fillet(edges=[p], tangent_chain=False, turn="mitre", overflow="roll_past") for p in picks], ""
    yield "keep_edges", [fillet(**alone, overflow="keep_edges")], ""
    yield "turn swept", [fillet(**alone, turn="swept", overflow="roll_past")], ""

    two = {e["index"]: beside(e, faces) for e in edges}
    pairs = []
    for e in near:
        if two[e["index"]] and two[e["index"]] not in pairs:
            pairs.append(two[e["index"]])
    whole = all(two[e["index"]] for e in near)
    yield "between faces", [fillet(between_faces=p) for p in pairs] if whole else None, "a face beside a picked edge is not named"

    border = lambda f: {e["index"] for e in edges if f in (two[e["index"]] or [])}  # noqa: E731
    mine = {e["index"] for e in near}
    full = [f for f in {f for p in pairs for f in p} if border(f) and border(f) <= mine]
    covered = set().union(*(border(f) for f in full)) if full else set()
    rest = [p for p, e in zip(picks, near) if e["index"] not in covered]
    yield "borders of faces", [fillet(faces=full)] + ([fillet(edges=rest, tangent_chain=False)] if rest else []) if full else None, "the picks are no face's whole border"

    rounds, used = [], set()
    flat = lambda f: faces[f].get("plane_normal")  # noqa: E731
    why, least = "no two picks are parallel lines on one flat face", math.inf
    for i, a in enumerate(near):
        for b in near[i + 1:]:
            if a is b or {a["index"], b["index"]} & used or not (straight(a) and straight(b)):
                continue
            sides_a, sides_b = two[a["index"]] or [], two[b["index"]] or []
            for middle in set(sides_a) & set(sides_b):
                along = sub(a["end"], a["start"])
                if middle not in faces or not flat(middle) or size(cross(along, sub(b["end"], b["start"]))) > 1e-6 * a["length"] * b["length"]:
                    continue
                width = size(cross(sub(b["start"], a["start"]), along)) / size(along)
                sides = [f for s in (sides_a, sides_b) for f in s if f != middle]
                if width < 1e-6:
                    continue        # two pieces of one line
                if abs(width - 2 * r) > 1e-4:
                    if abs(width - 2 * r) < least:
                        least = abs(width - 2 * r)
                        why = f"the flat face between two parallel picks is {width:.4g} mm wide, not 2 r = {2 * r:.4g}"
                elif len(sides) != 2 or not all(f in faces and flat(f) for f in sides) or size(cross(flat(sides[0]), flat(sides[1]))) > 1e-6:
                    least, why = 0, "the sides of a flat face 2 r wide are not two parallel planes"
                else:
                    rounds.append({"command": "solid.fillet", "params": {"body": body, "type": "full_round", "faces": [sides[0], middle, sides[1]]}})
                    used |= {a["index"], b["index"]}
    rest = [p for p, e in zip(picks, near) if e["index"] not in used]
    yield "full round", rounds + ([fillet(edges=rest, tangent_chain=False)] if rest else []) if rounds else None, why

    start = near[0]["start"] or picks[0]
    for chain in (True, False):
        end = "" if chain else " alone"
        yield "variable" + end, [fillet(edges=picks, tangent_chain=chain, type="variable", radius2=radius, start=start)], ""
    yield "spline alone", [fillet(edges=picks, tangent_chain=False, type="spline", radii=[radius], knots=[0, 0, 1, 1], start=start)], ""


def each_alone(before, near, faces, edges, radius, body, work, timeout):
    """Each pair of faces beside a pick on the body before the fillet, and all edges between the
    two (what `between_faces` rounds) given as edges: how many build either way, and the volumes that are not the same."""
    pairs = {}
    for e in near:
        if beside(e, faces):
            pairs[tuple(beside(e, faces))] = [x["mid"] for x in edges if set(beside(x, faces) or ()) == set(beside(e, faces))]
    count, unlike = [0, 0], []
    for two, points in list(pairs.items())[:16]:
        volumes = []
        for more in ({"edges": points, "tangent_chain": False, "turn": "auto"}, {"between_faces": list(two)}):
            answers, _ = run(before, [{"command": "solid.fillet", "params": {"body": body, "radius": radius, **more}},
                                      {"command": "inspect.measure", "params": {}}], work, timeout)
            volumes.append(depart.total(answers[-1]["bodies"])[1] if answers else None)
        count = [c + (v is not None) for c, v in zip(count, volumes)]
        if (volumes[0] is None) != (volumes[1] is None) or (volumes[0] and abs(volumes[0] - volumes[1]) > 1e-6 * volumes[0]):
            unlike.append((two, volumes))
    return min(len(pairs), 16), count, unlike


def number(document, expression):
    """The radius in mm, read from the parameters where it is a plain name."""
    known = {p["name"]: p for p in document.get("params", [])}
    for _ in range(9):
        if isinstance(expression, (int, float)):
            return float(expression)
        if expression in known:
            p = known[expression]
            expression = p.get("expr", p.get("expression", p.get("value")))
            continue
        found = re.fullmatch(r"\s*([-+\d.eE]+)\s*(mm|cm|in|)\s*", expression)
        return float(found[1]) * {"cm": 10, "in": 25.4}.get(found[2], 1) if found else math.nan
    return math.nan


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("file", type=Path)
    parser.add_argument("--feature")
    parser.add_argument("--component")
    parser.add_argument("--unchained", action="append", default=[], help="an earlier fillet that builds without its chain only")
    parser.add_argument("--out", type=Path, default=ROOT / "out" / "fusion" / "blend-forms")
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--importer", default=str(ROOT / "target" / "fast" / "autodesk2sc"))
    args = parser.parse_args()
    work = args.out / args.file.stem
    work.mkdir(parents=True, exist_ok=True)
    for kind in (["--keep-history", "--check-only"], ["--history-steps"]):
        subprocess.run([args.importer, str(args.file), "-o", str(work), *kind], check=True, stdout=subprocess.DEVNULL)
    report = json.loads((work / f"{args.file.stem}.report.json").read_text())
    document = json.loads((work / f"{args.file.stem}.history.json").read_text())
    for f in document["features"]:
        if f["name"] in args.unchained:
            f["tangent_chain"] = False
    names = {c["component"]: c["name"] for c in report["history"]["components"]}
    message = json.dumps(report["history"])
    refused = args.feature or next(iter(re.findall(r"[(;] ?([^:;]{1,60}): " + REFUSED, message)), None)
    at = next((i for i, f in enumerate(document["features"]) if f["type"] == "fillet" and f["name"] == refused
               and (not args.component or names.get(f["component"]) == args.component)), None)
    if at is None:
        return print(f"{args.file.name}: no fillet {refused!r}")
    feature = document["features"][at]
    others = {names.get(f["component"]) for f in document["features"] if f["type"] == "fillet" and f["name"] == refused}
    if len(others) > 1 and not args.component:
        print(f"{args.file.name}: {len(others)} components have a {refused}, the first is asked; --component takes another")
    component = feature["component"]
    own = [f for f in depart.alone(document, component)["features"]]
    here = next(i for i, f in enumerate(own) if f["id"] == feature["id"])
    base = re.sub(r" \(\d+\)$", "", feature["name"])
    after = here + 1
    while after < len(own) and own[after]["type"] == "fillet" and re.sub(r" \(\d+\)$", "", own[after]["name"]) == base:
        after += 1
    later = [{k: v for k, v in f.items() if k in ("edges", "radius", "body", "tangent_chain")} for f in own[here + 1:after]]
    before = {**depart.alone(document, component), "features": own[:here]}
    r = number(document, feature["radius"])
    found, words = picked(before, feature["edges"], feature.get("body"), work, args.timeout)
    print(f"{args.file.name} {names.get(component)} {feature['name']}: {len(feature['edges'])} edges, {r:g} mm, "
          f"{len(own) - after} features behind it, {len(later)} sets")
    if words:
        return print(f"  the body before it does not build: {words[:200]}")
    bodies, far, body, near, faces, edges = found
    if far > 1:         # SolidCraft carries no pick of a command so far; or the fillet is of several bodies
        return print(f"  not asked: a pick lies {far:.4f} mm off the nearest edge of the one body {body}")
    if far > 1e-3:
        print(f"  a pick lies {far:.4f} mm off the nearest edge")
    total = depart.total(bodies)
    files = [f for f in work.glob("steps-*.json") if json.loads(f.read_text())["component"] in (names.get(component), "")]
    steps, _ = depart.kept(files[0], work) if len(files) == 1 else (None, None)
    truth = None
    for i, step in enumerate(steps or []):
        if depart.same(total, depart.total(step)):
            truth = next((s for s in steps[i + 1:] if s and not depart.same(total, depart.total(s))), None)
    if truth is None and after == len(own) and steps:
        truth = steps[-1]
    print("  the file: " + (depart.shown(depart.total(truth))[:60] if truth else "no step to compare with") + f"; before: {total[1]:.9g} mm3")
    for name, commands, why in forms(feature["edges"], near, faces, edges, feature["radius"], r, body):
        if commands is None:
            print(f"  {name:17} not asked: {why}")
            continue
        began = time.monotonic()
        commands = commands + [{"command": "solid.fillet", "params": p} for p in later] + [{"command": "inspect.measure", "params": {}}]
        answers, words = run(before, commands, work, args.timeout)
        took = time.monotonic() - began
        if words:
            words = re.sub(r"^.*?(the fillet is|SMLib|the blend)", r"\1", words)
            print(f"  {name:17} refused, {took:.0f} s: {words[:230]}")
            continue
        now = depart.total(answers[-1]["bodies"])
        verdict = "not compared" if not truth else "THE FILE'S SOLID" if depart.same(now, depart.total(truth)) else "another solid"
        print(f"  {name:17} builds, {took:.0f} s: {verdict}: {depart.shown(now)[:60]}")
    n, (by_edges, by_faces), unlike = each_alone(before, near, faces, edges, feature["radius"], body, work, args.timeout)
    print(f"  each pair of faces alone: {n} pairs, {by_edges} build by their edges, {by_faces} by the faces")
    for two, volumes in unlike:
        print(f"    unlike: {' and '.join(two)}: {volumes[0]} mm3 by edges, {volumes[1]} by faces")


if __name__ == "__main__":
    main()
