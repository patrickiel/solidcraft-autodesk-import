#!/usr/bin/env python3
"""Record the result of a full corpus run.

    python3 tools/record_run.py "what changed since the last run" [REPORT.json] [--commit REV] [--date YYYY-MM-DD] [--docs DIR]
    python3 tools/record_run.py --render [--docs DIR]
    python3 tools/record_run.py --system fusion "what changed since the last run" [REPORT.json]
        (a run of tools/check_fusion.py, default out/fusion/check-fusion.json, into
        docs/results-fusion.json: Fusion's runs are numbered and counted on their own, in designs)

Run it once after every full `python3 tools/corpus.py run`. The report is
out/check-report.json unless another one is named. docs/results.json is the record
(one object per run, counts and percentages); docs/RESULTS.md is the same for people
and is rewritten from it every time, so edit neither by hand.

Parts are counted twice: every file, and distinct file names (the corpus holds most
parts in several releases); a distinct part counts as exact when every copy is exact.

Each kind of file is recorded apart (tools/check.py KINDS), never in one total: the parts'
counts are the run's own fields, as in every run before; the assemblies' are the block
`assemblies` of the run, from check-assemblies.json beside the report, taken only when its
record (check-assemblies.run.json) names the same importer binary and SolidCraft build as the
parts' report. A run without the block did not measure them (runs 1 to 41: parts only); it is
not a run with none. A report of a sample (--sample, --assembly-sample) is not recorded into
docs/. --docs DIR writes results.json, RESULTS.md and the picture there instead (a scratch
record; the progress page then goes beside the report, and the README stays as it is).

The README's picture docs/img/overview.svg (its PNG beside it, tools/svgpng.py) and the README's
block between <!-- overview: ... --> and <!-- /overview --> are written every time from the
recorded runs and docs/readers.json: other programs' counts, a row per system and reader entered
by hand after a benchmark ("name", "version", "date", "full" of "base" files), then --render.
"""
import argparse, collections, datetime, html, json, os, re, subprocess, sys
import svgpng                               # the PNG beside each chart of docs/img

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "docs", "results.json")
TABLE = os.path.join(ROOT, "docs", "RESULTS.md")
CHART = os.path.join(ROOT, "docs", "img", "overview.svg")
README = os.path.join(ROOT, "README.md")
# Other programs' results on the same files, measured by hand (readers()).
READERS = os.path.join(ROOT, "docs", "readers.json")
# Fusion's runs: a system's numbers are its own (tools/check_fusion.py; --system fusion).
FUSION_DATA = os.path.join(ROOT, "docs", "results-fusion.json")
FUSION_VERDICTS = [("solids", "SOLIDS"), ("incomplete", "INCOMPLETE"), ("no_reference", "NO REFERENCE"),
                   ("no_solid", "NO SOLID"), ("timeout", "TIMEOUT"), ("error", "ERROR")]
VERDICTS = [("exact", "EXACT"), ("within_tolerance", "WITHIN TOLERANCE"), ("import_only", "IMPORT ONLY"),
            ("differs", "DIFFERS"), ("no_reference", "NO REFERENCE"), ("no_solid", "NO SOLID")]
# What the plugin would give (the check's second measurement, `plugin.gives` of each part).
PLUGIN = [("history", "history"), ("import_only", "import only"), ("exact_body", "exact body"),
          ("history_unchecked", "history unchecked"), ("not_known", "not known")]
MEANING = """
## What the results mean

Each part's rebuilt history is compared with the solid stored in the file: body count, volume,
surface area, bounding box and centre of mass.

- **Exact**: the rebuilt history equals the stored solid.
- **Within tolerance**: equal within the accuracy of approximated faces stored in the file.
- **Import only**: equal, but the part has no history of its own (its body was imported whole or
  derived from another part in Inventor). Counted in Differs before run 8.
- **Correct** = exact + within tolerance + import only + no solid: what the user gets right.
- **Differs**: the history does not match yet; the plugin gives the exact solid as one body.
- **No reference**: the stored solid cannot be read yet, so the part is not checked.
- **No solid**: the file holds no solid body (sketches, skeletons, surfaces only) and the rebuilt
  history builds none, so there is nothing to compare; counted as correct (never as exact). Older runs
  counted these parts in No reference (a dash).
- **Other**: the check timed out, the rebuild failed, or the file could not be read.
- **Plugin gives history**: the results above are measured on the command script, which is run
  again without what SolidCraft refuses. The plugin writes a design document and has no second
  try; this column is the share of parts whose document, measured once, equals the stored solid
  with no feature lost, so that the plugin hands the user the history (measured since it has a
  number; a dash before).

Runs 1 to 6 used 4979 parts; from run 7 on, 2231 parts from public GitHub projects were added.

Assemblies (`.iam`) are counted on their own, never added to the parts. An assembly has no
stored solid of its own: each placed body is compared with its part's stored solid moved by the
composed placement (docs/inventor/MAPPING.md "Checking an assembly").

- **Exact**: every occurrence of the file is placed and every body is where its part and
  placement put it.
- **Incomplete**: what is placed is right, but occurrences are left out (file not found, no solid
  that can be carried over, ...) or placements not compared.
- **Differs**: a body is elsewhere, missing or extra, or SolidCraft did not open the design.
- **No reference**: nothing could be compared (nothing placed, or no part measured).
- **Bodies measured**: placed bodies SolidCraft measured in the design; the others are checked
  from the document's placements only (their parts are slow to measure).
- **Constraints**: read from the file, written as SolidCraft constraints, refused by SolidCraft,
  and not imported (refused counted apart).
- **Plugin exact**: the same check on the design the plugin would give (only the files below the
  opened assembly's folder); a dash when it was not measured.

Runs 1 to 41 measured parts only.
"""
# The assemblies' verdicts (tools/check_assembly.py) under the keys of their block.
ASSEMBLY_VERDICTS = [("exact", "ASSEMBLY EXACT"), ("incomplete", "ASSEMBLY INCOMPLETE"), ("differs", "ASSEMBLY DIFFERS"),
                     ("no_reference", "NO REFERENCE"), ("timeout", "TIMEOUT"), ("error", "ERROR")]
REFUSED = "assembly-constraint-refused"
def pct(n, total):
    return round(100 * n / total, 2) if total else 0.0


# The terms of a private upload begin so (corpus/SYSTEM/sources.json): its files are named in
# nothing that is published, and a row is.
PRIVATE = "Testing only"


def unnamed_sources(system="inventor"):
    """The corpus folders whose files a row does not name: the private uploads."""
    try: sources = json.load(open(os.path.join(ROOT, "corpus", system, "sources.json")))["sources"]
    except (OSError, ValueError, KeyError, TypeError): return set()
    return {s.get("name") for s in sources if (s.get("terms") or "").startswith(PRIVATE)}


def late(found, rows=None, private=None):
    """A run's new timeouts for its row: [{file, before}] of the files that had a result in the
    run before and ran out of time in this one (`new_timeouts` of the check's record), each by
    its file name, the file of a private upload by none. `tools/release.py verify` takes a
    count that fell only by such files as not fallen, and the notes name them. `ended` on one
    whose process a signal ended (a crash, the kernel at the memory cap): it did not run out of
    time and explains no fall. A part whose plugin route alone ran out of time has its verdict
    and is left out. With the parts' `rows`: `distinct` on the entry whose file name would be a
    distinct exact part had its files not run out of time, once for a name."""
    private = unnamed_sources() if private is None else private
    found = [t for t in found or [] if not t.get("route")]
    ran_out = {t["file"] for t in found if t["before"] == "EXACT" and not t.get("ended")}
    names = {}
    for p in rows or []:
        names.setdefault(os.path.basename(p["part"]), []).append((p["result"] == "EXACT", p["part"] in ran_out))
    costs = {name for name, v in names.items() if all(e or t for e, t in v) and not all(e for e, _ in v)}
    out = []
    for t in found:
        label, name = t["file"].replace("\\", "/"), os.path.basename(t["file"].replace("\\", "/"))
        entry = {} if label.split("/")[0] in private else {"file": name}
        entry["before"] = t["before"]
        if t.get("ended"): entry["ended"] = True
        elif t["before"] == "EXACT" and name in costs:
            entry["distinct"] = True; costs.discard(name)
        out.append(entry)
    return out


def measure(report):
    parts = json.load(open(report))
    n = len(parts)
    run = {"parts": n}
    for key, verdict in VERDICTS:
        run[key] = sum(1 for p in parts if p["result"] == verdict)
    run["other"] = n - sum(run[k] for k, _ in VERDICTS)
    names = {}
    for p in parts:
        names.setdefault(os.path.basename(p["part"]), []).append(p["result"] == "EXACT")
    run["distinct_parts"] = len(names)
    run["distinct_exact"] = sum(1 for v in names.values() if all(v))
    run["percent"] = {k: pct(run[k], n) for k in [k for k, _ in VERDICTS] + ["other"]}
    run["percent"]["distinct_exact"] = pct(run["distinct_exact"], len(names))
    gives = [p["plugin"]["gives"] for p in parts if p.get("plugin")]
    if gives:      # the check measured the document route too
        run["plugin"] = {key: gives.count(name) for key, name in PLUGIN}
        run["plugin"]["exact_but_exact_body"] = sum(1 for p in parts if p["result"] == "EXACT" and p.get("plugin", {}).get("gives") == "exact body")
        run["percent"]["plugin_history"] = pct(run["plugin"]["history"], n)
    try: record = json.load(open(report[:-len(".json")] + ".run.json"))
    except (OSError, ValueError): record = {}
    took = record.get("seconds")
    if took is not None: run["seconds"] = took      # the parts' phase of the run (a pass by hand over its timeouts is not in it)
    ran_out = late(record.get("new_timeouts"), parts)
    if ran_out: run["new_timeouts"] = ran_out
    return run


def measure_assemblies(rows, record):
    """The block `assemblies` of a run: the rows of check-assemblies.json counted, with its record."""
    n = len(rows)
    b = {"assemblies": n}
    for key, verdict in ASSEMBLY_VERDICTS:
        b[key] = sum(1 for r in rows if r["result"] == verdict)
    b["percent"] = {k: pct(b[k], n) for k, _ in ASSEMBLY_VERDICTS}
    total = lambda key, sub="totals", rs=rows: sum((r.get(sub) or {}).get(key, 0) for r in rs)
    left = collections.Counter()
    for r in rows: left.update(r.get("left_out") or {})
    b["occurrences"] = {"read": total("occurrences"), "placed": total("placed"), "suppressed": sum(r.get("suppressed", 0) for r in rows),
                        "left_out": sum(left.values()), "left_out_by_reason": dict(left.most_common(8))}
    b["bodies"] = {k: total(k, "bodies") for k in ("expected", "measured", "placement_only", "not_compared")}
    c = [r["constraints"] for r in rows if r.get("constraints")]
    read, written = sum(x.get("read") or 0 for x in c), sum(x.get("written") or 0 for x in c)
    refused = sum((x.get("left_out") or {}).get(REFUSED, 0) for x in c)
    b["constraints"] = {"read": read, "written": written, "refused": refused, "not_imported": read - written - refused}
    subs = [r["plugin"] for r in rows if r.get("plugin")]
    if subs:       # the check measured what the plugin would give (--plugin)
        b["plugin"] = {k: sum(1 for s in subs if s["result"] == v) for k, v in ASSEMBLY_VERDICTS}
        b["plugin"]["placed"] = total("placed", rs=subs)
        b["percent"]["plugin_exact"] = pct(b["plugin"]["exact"], n)
    if record.get("imported"): b["imported"] = record["imported"]      # what split() takes; `unknown` is part of not_yet
    if record.get("seconds") is not None: b["seconds"] = record["seconds"]
    ran_out = late(record.get("new_timeouts"))
    if ran_out: b["new_timeouts"] = ran_out
    return b


# The second stage of Fusion's check: each file written as a design and opened, counted in files.
FUSION_OPENED = [("exact", "DESIGN EXACT"), ("incomplete", "DESIGN INCOMPLETE"), ("differs", "DESIGN DIFFERS"),
                 ("no_reference", "NO REFERENCE"), ("no_solid", "NO SOLID"), ("timeout", "TIMEOUT"), ("error", "ERROR")]


# The third stage (check_fusion.py --plugin): each file imported through the installed plugin, counted in files.
FUSION_PLUGIN = [("exact", "PLUGIN EXACT"), ("incomplete", "PLUGIN INCOMPLETE"), ("unchecked", "PLUGIN UNCHECKED"), ("differs", "PLUGIN DIFFERS"),
                 ("no_reference", "NO REFERENCE"), ("no_solid", "NO SOLID"), ("refused", "REFUSED"), ("timeout", "TIMEOUT"), ("error", "ERROR")]


def exact_by_history(through):
    """The files the plugin gives exact, by what became of their history: whole (every component
    that has one keeps it), no_history (the file has none to keep), partly (some components keep
    theirs), solids (none does, or the report does not say). None when no row tells its history."""
    import check_fusion
    rows = [x.get("history") for x in through if x["result"] == "PLUGIN EXACT"]
    if not any(rows): return None
    of = lambda h: ("solids" if not h else "whole" if check_fusion.is_history(h) else "partly" if check_fusion.is_partly(h)
                    else "no_history" if check_fusion.history_components(h)[0] == 0 else "solids")
    got = collections.Counter(map(of, rows))
    return {k: got[k] for k in ("whole", "no_history", "partly", "solids")}


def measure_fusion(report):
    """The counts of a report of tools/check_fusion.py, and why it is not to be recorded (a
    sample) or None."""
    got = json.load(open(report))
    rows = got["designs"]
    run = {"designs": len(rows), "files": got["files"]}
    for key, verdict in FUSION_VERDICTS:
        run[key] = sum(1 for r in rows if r["result"] == verdict)
    run["bodies"] = sum(r.get("solids", 0) for r in rows)
    run["not_solids"] = sum(r.get("others", 0) for r in rows)
    if got.get("solidcraft"): run["solidcraft"] = got["solidcraft"]
    opened = [r["opened"] for r in rows if r.get("opened")]
    if opened:                                # the run wrote each file as a design and opened it
        o = {"files": len(opened)}
        for key, verdict in FUSION_OPENED:
            o[key] = sum(1 for x in opened if x["result"] == verdict)
        t = lambda name: sum((x.get("totals") or {}).get(name, 0) for x in opened)
        o["bodies"] = {"distinct": t("bodies"), "places": t("bodies_placed")}      # a body of a component placed n times is in n places
        o["occurrences"] = {"read": t("occurrences"), "placed": t("placed")}
        run["opened"] = o
        import check_fusion                   # its count of the files and components that keep their history
        h = check_fusion.history_counts(rows)
        if h[0]:
            run["history"] = {"whole": h[1], "partly": h[2], "components": h[3], "kept": h[4]}
            if len(h) > 8 and (h[6] or h[8]):  # components with no history to import: counted apart from "components"
                run["history"].update({"base_only": h[6], "no_history": h[8]})
            near = sum(len(check_fusion.within_components(x.get("history"))) for x in opened)
            if near: run["history"]["within_tolerance"] = near      # of "kept": components that equal a stored solid only within its tolerance
    through = [x["plugin"] for x in opened if x.get("plugin")]
    if through:                               # the run imported each file through the plugin (--plugin)
        run["plugin"] = dict({"files": len(through)}, **{key: sum(1 for x in through if x["result"] == verdict) for key, verdict in FUSION_PLUGIN})
        kept = exact_by_history(through)
        if kept: run["plugin"]["exact_by_history"] = kept
    if got.get("seconds") is not None: run["seconds"] = got["seconds"]      # the run (a pass by hand over its timeouts is not in it)
    return run, got.get("sample")


# The plugin stage's verdicts as RESULTS.md names them.
FUSION_PLUGIN_NAMES = [(k, v.replace("PLUGIN ", "").capitalize()) for k, v in FUSION_PLUGIN]


def fusion_runs():
    try: return json.load(open(FUSION_DATA))
    except (OSError, ValueError): return []


def fusion_section(runs):
    """Fusion's part of RESULTS.md: the latest run and every run, counted in designs."""
    if not runs:
        return ["\n## Fusion designs (.f3d, .f3z)\n\nNo run yet: their solids are read, and nothing opens.\n"]
    r = runs[-1]; n = r["designs"]
    date = datetime.date.fromisoformat(r["date"]).strftime("%-d %B %Y")
    out = [f"\n## Fusion designs (.f3d, .f3z)\n\nA run measures the solids the importer reads from each design, as SolidCraft reads them, then each file "
           f"written as a design on the command line and opened, and, when the run has that stage, what the plugin gives for each file. "
           f"Latest: run {r['run']}, {date}, {n} designs in {r['files']} files.\n\n",
           "| Result | Designs | Share |\n|---|---:|---:|\n"]
    out += [f"| {'**' if k == 'solids' else ''}{v.capitalize()}{'**' if k == 'solids' else ''} | {r.get(k, 0)} | {share(r.get(k, 0), n)} |\n" for k, v in FUSION_VERDICTS]
    out.append(f"\n{r['bodies']} solid bodies carried over and read by SolidCraft as written.\n\n"
               "| Run | Date | Designs | Solids | Incomplete | No reference | No solid | Timeout | Error |\n|---:|---|---:|---:|---:|---:|---:|---:|---:|\n")
    for r in reversed(runs):
        n = r["designs"]
        out.append(f"| {r['run']} | {r['date']} | {n} | **{share(r['solids'], n)}** | " + " | ".join(share(r.get(k, 0), n) for k, _ in FUSION_VERDICTS[1:]) + " |\n")
    done = [r for r in runs if r.get("opened")]
    if done:
        o = done[-1]["opened"]; f = o["files"]
        out.append(f"\n### Opened as designs\n\nEach file written as one design (a `.f3z` with its member designs) and opened in SolidCraft: "
                   f"{o['bodies']['distinct']:,} solid bodies in {o['bodies']['places']:,} places, {o['occurrences']['placed']:,} of "
                   f"{o['occurrences']['read']:,} occurrences placed in run {done[-1]['run']}.\n\n"
                   "| Run | Date | Files | Exact | Incomplete | Differs | No reference | No solid | Timeout | Error |\n|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|\n")
        for r in reversed(done):
            o = r["opened"]; f = o["files"]
            out.append(f"| {r['run']} | {r['date']} | {f} | **{share(o['exact'], f)}** | " + " | ".join(share(o.get(k, 0), f) for k, _ in FUSION_OPENED[1:]) + " |\n")
        h = done[-1].get("history")
        if h:
            out.append(f"\nWith their feature history in run {done[-1]['run']}: {h['whole']:,} files whole and {h['partly']:,} in part "
                       f"({h['kept']:,} of {h['components']:,} components with solid bodies"
                       + (f"; {h['base_only']:,} more components are of base features only and {h['no_history']:,} in designs that store no history"
                          if "no_history" in h else "")
                       + (f"; {h['within_tolerance']:,} of those kept equal an approximated stored solid within its tolerance, not exactly" if h.get("within_tolerance") else "")
                       + "); the other files open as their exact solids.\n")
        out.append("\n- **Exact**: every body and occurrence of the file is in the design, each body where its chain of occurrences has it "
                   "(volume, area and centre of mass of its stored solid).\n"
                   "- **Incomplete**: what is placed is right; bodies or occurrences are left out, each named.\n"
                   "- **Differs**: a body is not where the file has it, or SolidCraft did not open the design.\n")
    done = [r for r in runs if r.get("plugin")]
    if done:
        p = done[-1]["plugin"]; f = p["files"]
        out.append(f"\n### Through the plugin\n\nEach file imported by the installed plugin and its bodies compared with those the command line places, "
                   f"counted apart from the files opened as designs: {p['exact']:,} of {f:,} files exact in run {done[-1]['run']}"
                   + "".join(f", {p.get(k, 0):,} {v.lower()}" for k, v in FUSION_PLUGIN_NAMES[1:] if p.get(k, 0)) + ".\n\n"
                   "| Run | Date | Files | " + " | ".join(v for _, v in FUSION_PLUGIN_NAMES) + " |\n|---:|---|---:|" + "---:|" * len(FUSION_PLUGIN_NAMES) + "\n")
        for r in reversed(runs):
            p = r.get("plugin"); f = p["files"] if p else 0
            cells = [f"**{share(p['exact'], f)}**"] + [share(p.get(k, 0), f) for k, _ in FUSION_PLUGIN_NAMES[1:]] if p else ["–"] * len(FUSION_PLUGIN_NAMES)
            out.append(f"| {r['run']} | {r['date']} | {f if p else '–'} | " + " | ".join(cells) + " |\n")
        out.append("\n- **Exact**: every body the command line places is in the plugin's design, nothing else, nothing left out.\n"
                   "- **Incomplete**: what is in the design is right; bodies are left out, each named.\n"
                   "- **Unchecked**: as exact or incomplete, but SolidCraft confirmed no body inside the plugin; the import report says so first.\n"
                   "- **Differs**: a body that is not the command line's, or one missing that the report does not name.\n"
                   "- **Refused**: the import ended with a message and no design.\n")
    out.append("\n")
    out += [f"- **Fusion run {r['run']}** (`{r['commit']}`): {r['change']}\n" for r in reversed(runs)]
    out.append("\n- **Solids**: every solid body of the design is carried over, and SolidCraft reads each as it was written "
               "(closed, the same number of bodies, no face left out or turned over).\n"
               "- **Incomplete**: what is carried over is read as written; solid bodies are left out.\n"
               "- **No reference**: SolidCraft does not read a solid as written, or it cannot be read at all.\n"
               "- **No solid**: the design holds no solid body (sketches, surfaces, or only other designs).\n")
    return out


def beside(report):
    """The blocks of the other kinds measured with the parts' report: {key: block}. A kind's report
    is taken when its record names the same importer binary and SolidCraft build."""
    import check                  # the kinds and their report files
    folder = os.path.dirname(os.path.abspath(report))
    try: parts = json.load(open(os.path.join(folder, os.path.basename(report)[:-len(".json")] + ".run.json")))
    except (OSError, ValueError): parts = {}
    blocks = {}
    for kind in check.KINDS[1:]:
        base = os.path.join(folder, kind["report"])
        try: rows, record = json.load(open(base + ".json")), json.load(open(base + ".run.json"))
        except (OSError, ValueError):
            print(f"{kind['title']}: no report with its record beside {report}; not recorded", file=sys.stderr); continue
        other = [k for k in ("importer", "solidcraft") if parts.get(k) != record.get(k)]
        if other:
            print(f"{kind['title']}: their report was written with another {' and '.join(other)} than the parts'; not recorded", file=sys.stderr); continue
        blocks[kind["key"]] = dict(MEASURE[kind["key"]](rows, record), sample=True) if record.get("sample") else MEASURE[kind["key"]](rows, record)
    return blocks


MEASURE = {"assemblies": measure_assemblies}      # a kind's block, by its key in tools/check.py KINDS


def solidcraft_of(report):
    """The SolidCraft version the parts' report was measured with ("0.49.1" of the record's build
    "0.49.1-258289760-1795608472"), or None without a record."""
    try: build = json.load(open(report[:-len(".json")] + ".run.json")).get("solidcraft") or ""
    except (OSError, ValueError): return None
    return build.split("-")[0] or None


def sampled(report, blocks):
    """The kinds whose report is of a sample."""
    try: parts = json.load(open(report[:-len(".json")] + ".run.json"))
    except (OSError, ValueError): parts = {}
    return (["parts"] if parts.get("sample") else []) + [k for k, b in blocks.items() if b.get("sample")]


def share(n, total):
    p = 100 * n / total if total else 0.0
    return "<0.1 %" if 0 < p < 0.05 else f"{p:.1f} %"


def latest_assemblies(runs):
    """The latest run's assemblies (or the last run that measured them) as a table of their own."""
    a = next((r for r in reversed(runs) if "assemblies" in r), None)
    out = ["\n### Assemblies (.iam)\n\n"]
    if not a:
        return out + ["No run has measured the assemblies yet (runs 1 to 41 measured parts only).\n"]
    b, n = a["assemblies"], a["assemblies"]["assemblies"]
    row = lambda name, v, sub=False: (f"| &emsp;{name} | {v} | {share(v, n)} |\n" if sub else f"| **{name}** | **{v}** | **{share(v, n)}** |\n")
    o, bd, c = b["occurrences"], b["bodies"], b["constraints"]
    reasons = ", ".join(f"`{k}` {v}" for k, v in o["left_out_by_reason"].items()) or "none"
    out += ([f"Measured in run {a['run']}, not in run {runs[-1]['run']}.\n\n"] if a is not runs[-1] else []) + [
        f"{n} assemblies{' (a sample)' if b.get('sample') else ''}, counted apart from the parts.\n\n",
        "| Result | Assemblies | Share |\n|---|---:|---:|\n",
        row("Exact", b["exact"]), row("Incomplete (occurrences left out)", b["incomplete"]), row("Differs", b["differs"]),
        row("Unchecked or failed", b["no_reference"] + b["timeout"] + b["error"]), row("No reference", b["no_reference"], True),
        row("Timeout", b["timeout"], True), row("Error", b["error"], True),
        f"\nOccurrences: {o['read']} read, {o['placed']} placed, {o['suppressed']} suppressed (not placed, as Inventor shows them), "
        f"{o['left_out']} left out; the most by reason: {reasons}.\n\n",
        f"Placed bodies: {bd['expected']}; {bd['measured']} measured, {bd['placement_only']} placement only, {bd['not_compared']} not compared.\n\n",
        f"Constraints: {c['read']} read, {c['written']} written, {c['refused']} refused by SolidCraft, {c['not_imported']} not imported.\n"]
    s = split("assemblies", a)
    if s:
        out.append(f"\nFully imported (every part in place and itself fully imported): {s['full']} of the {s['base']} that hold a solid ({share(s['full'], s['base'])}); "
                   f"shape only {s['shape']}, not yet {s['not_yet']} (of them {b['imported'].get('unknown', 0)} exact with a part whose answer is not known).\n")
    if "plugin" in b:
        p = b["plugin"]
        out.append(f"\nThe plugin would give: {p['exact']} exact ({share(p['exact'], n)}), {p['incomplete']} incomplete, {p['differs']} differ, "
                   f"{p['no_reference'] + p['timeout'] + p['error']} unchecked or failed; {p['placed']} occurrences placed.\n")
    return out


def all_assemblies(runs):
    """Every run that measured the assemblies, newest first."""
    done = [r for r in reversed(runs) if "assemblies" in r]
    out = ["\n### Assemblies (.iam)\n\n"]
    if not done:
        return out + ["None yet: runs 1 to 41 measured parts only.\n"]
    out += ["Newest first. Shares of all assemblies in that run; runs without a row measured parts only.\n\n",
            "| Run | Date | Assemblies | Exact | Incomplete | Differs | No reference | Timeout | Error | Occurrences placed | Bodies measured | Constraints written | Plugin exact |\n",
            "|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n"]
    for r in done:
        b = r["assemblies"]; n = b["assemblies"]
        cell = lambda k: share(b[k], n)
        out.append(f"| {r['run']} | {r['date']} | {n} | **{cell('exact')}** | {cell('incomplete')} | {cell('differs')} | {cell('no_reference')} | "
                   f"{cell('timeout')} | {cell('error')} | {b['occurrences']['placed']} of {b['occurrences']['read']} | "
                   f"{b['bodies']['measured']} of {b['bodies']['expected']} | {b['constraints']['written']} of {b['constraints']['read']} | "
                   f"{share(b['plugin']['exact'], n) if 'plugin' in b else '–'} |\n")
    return out


def render(runs):
    out = ["<!-- Written by tools/record_run.py from docs/results.json; do not edit by hand. -->\n",
           "# Test results\n\n",
           "How the importer does on the test corpus, measured after every full run: Inventor's parts and\n"
           "assemblies first, Fusion's designs after them. Each system has its own files, runs and numbers.\n"]
    if runs:
        r = runs[-1]
        n = r["parts"]
        date = datetime.date.fromisoformat(r["date"]).strftime("%-d %B %Y")
        get = lambda k: r.get(k, 0)
        correct = get("exact") + get("within_tolerance") + get("import_only") + get("no_solid")
        unchecked = get("no_reference") + get("other")
        row = lambda name, v, sub=False: (f"| &emsp;{name} | {v} | {share(v, n)} |\n" if sub
                                          else f"| **{name}** | **{v}** | **{share(v, n)}** |\n")
        out += [f"\n## Latest: run {r['run']}, {date}\n\n",
                f"{r['change'][0].upper() + r['change'][1:]}.\n\n### Parts (.ipt)\n\n",
                f"{n} parts.\n\n",
                "| Result | Parts | Share |\n|---|---:|---:|\n",
                row("Correct", correct), row("Exact", get("exact"), True),
                row("Within tolerance", get("within_tolerance"), True), row("Import only", get("import_only"), True),
                row("No solid in the file", get("no_solid"), True) if "no_solid" in r else "",
                row("Differs (exact solid, no history)", get("differs")),
                row("Unchecked or failed", unchecked), row("No reference", get("no_reference"), True),
                row("Other", get("other"), True),
                f"\nCounted by file name instead ({r['distinct_parts']} distinct parts, each exact only when "
                f"every copy is): {r['distinct_exact']} exact ({share(r['distinct_exact'], r['distinct_parts'])}).\n",
                *latest_assemblies(runs),
                "\n## All runs\n\n### Parts (.ipt)\n\nNewest first. Shares of all parts in that run.\n\n",
                "| Run | Date | Parts | Correct | Exact | Import only | Differs | No reference | No solid | Other | Plugin gives history |\n",
                "|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n"]
        for r in reversed(runs):
            n = r["parts"]
            c = r["exact"] + r["within_tolerance"] + r.get("import_only", 0) + r.get("no_solid", 0)
            cell = lambda k: share(r[k], n) if k in r else "–"
            out.append(f"| {r['run']} | {r['date']} | {n} | **{share(c, n)}** | {cell('exact')} | "
                       f"{cell('import_only')} | {cell('differs')} | {cell('no_reference')} | {cell('no_solid')} | {cell('other')} | "
                       f"{share(r['plugin']['history'], n) if 'plugin' in r else '–'} |\n")
        out.append("\nBefore run 8, import-only parts were counted in Differs, so Correct is lower there. "
                   "Before run 26, files with no solid body were counted in No reference.\n")
        out += all_assemblies(runs)
        out.append("\n## What changed\n\n")
        for r in reversed(runs):
            out.append(f"- **Run {r['run']}** (`{r['commit']}`): {r['change']}\n")
    out.append(MEANING)
    out += fusion_section(fusion_runs())
    open(TABLE, "w").write("".join(out))
    write_overview(runs, fusion_runs())


# What a user gets of the files that hold a solid, in three groups under one naming: the README's
# picture and the progress page's headline tiles take it from split() alone.
NAMES = {"full": "Fully imported", "shape": "Shape only", "not_yet": "Not yet"}


def split(kind, run):
    """{base, full, shape, not_yet} of a run's files of `kind` (inventor: its parts; fusion: its
    files; assemblies), or None when the run did not record it. The base is every file that holds a
    solid. Full: the exact shape with its whole history, or a solid that was only a solid in the
    file. Shape: the exact solid of a file whose history, or a part of it, is lost. Not yet: the
    rest. The assemblies' is their block's `imported` (check_assembly.imported): full with every part in
    place and itself fully imported; those without any solid are outside the base, as such parts are."""
    if kind == "inventor":
        p = run.get("plugin") or {}
        if "no_solid" not in run or not all(k in p for k in ("history", "import_only", "exact_body")): return None
        base, full, shape = run["parts"] - run["no_solid"], p["history"] + p["import_only"], p["exact_body"]
    elif kind == "fusion":
        p = run.get("plugin") or {}; h = p.get("exact_by_history")
        if not h: return None
        base, full, shape = p["files"] - p["no_solid"], h["whole"] + h["no_history"], h["partly"] + h["solids"]
    else:
        s = (run.get("assemblies") or {}).get("imported")
        if not s: return None
        base, full, shape = s["full"] + s["shape"] + s["not_yet"], s["full"], s["shape"]
    return {"base": base, "full": full, "shape": shape, "not_yet": base - full - shape} if base > 0 else None


def last_split(kind, runs):
    """(run, its split) of the latest run that recorded one, or (None, None)."""
    return next(((r, s) for r in reversed(runs) for s in [split(kind, r)] if s), (None, None))


def readers(system):
    """The other programs' rows of docs/readers.json for `system` ({name, version, date, full,
    base}: entered by hand after a benchmark, each share on its own base). One without a count is
    left out."""
    try: rows = json.load(open(READERS, encoding="utf-8"))[system]["readers"]
    except (OSError, ValueError, KeyError): return []
    return [r for r in rows if r.get("full") is not None and r.get("base")]


day = lambda iso: datetime.date.fromisoformat(iso).strftime("%-d %B %Y")
whole = lambda n, total: f"{100 * n / total:.0f} %"
SYSTEMS = [("fusion", "Fusion designs"), ("inventor", "Inventor parts")]      # the picture's systems, left to right


def overview_text(splits):
    """The picture in words: its aria-label and the README's alt text."""
    out = []
    for key, title in SYSTEMS:
        s = splits.get(key)
        if not s: continue
        said = f"{title}: " + ", ".join(f"{whole(s[k], s['base'])} {NAMES[k].lower()}" for k in NAMES)
        others = [f"{r['name']} {whole(r['full'], r['base'])}" for r in readers(key)]
        out.append(said + (f" (fully imported by other readers: {', '.join(others)})" if others else ""))
    return "; ".join(out)


def overview(splits):
    """The README's picture: for each system a grid of 100 squares in the three groups of split(),
    and under it the fully imported share beside the other readers'."""
    W, ROW, TOP = 760, 29, 270
    rows = {key: [("Autodesk Import", splits[key]["full"], splits[key]["base"])] + [(r["name"], r["full"], r["base"]) for r in readers(key)]
            for key, _ in SYSTEMS if splits.get(key)}
    end = TOP + ROW * max([2, *map(len, rows.values())]) + 16
    H = end + 58
    esc = lambda s: html.escape(s, quote=True)
    text = lambda x, y, s, size=14, w=400, cls="", a="start": (
        f'<text x="{x:g}" y="{y:g}" font-size="{size}" font-weight="{w}"' + (f' class="{cls}"' if cls else "")
        + (f' text-anchor="{a}"' if a != "start" else "") + f'>{esc(s)}</text>')
    rect = lambda x, y, w, h, cls, rx=3: f'<rect x="{x:g}" y="{y:g}" width="{round(w, 1):g}" height="{h:g}" rx="{rx}" class="{cls}"/>'
    line = lambda x1, y1, x2, y2: f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" class="ln"/>'
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-label="{esc(overview_text(splits))}">',
           "<style>",
           "svg{--bg:#fcfcfb;--ink:#0b0b0b;--ink2:#52514e;--line:rgba(11,11,11,.12);--track:#e9e8e3;--me:#257de0;--ot:#a3a299}",
           "@media (prefers-color-scheme:dark){svg{--bg:#1a1a19;--ink:#f0efec;--ink2:#c3c2b7;--line:rgba(255,255,255,.12);--track:#30302e;--me:#338ced;--ot:#8b8a82}}",
           "text{font-family:system-ui,-apple-system,'Segoe UI',sans-serif;fill:var(--ink)}",
           "text.s{fill:var(--ink2)}.ln{stroke:var(--line)}.track{fill:var(--track)}.other{fill:var(--ot)}",
           ".full{fill:var(--me)}.shape{fill:var(--me);fill-opacity:.38}.not_yet{fill:#d03b3b}",
           "</style>",
           f'<rect x=".5" y=".5" width="{W - 1}" height="{H - 1}" rx="8" fill="var(--bg)" stroke="var(--line)"/>']
    for i, (key, title) in enumerate(SYSTEMS):
        x, s = 24 + i * 378, splits.get(key)
        out.append(text(x, 42, title, 22, 700))
        if not s:
            out.append(text(x, 72, "Not measured yet", 14, cls="s")); continue
        full, bad = (round(100 * s[k] / s["base"]) for k in ("full", "not_yet"))
        for n in range(100):
            out.append(rect(x + n % 10 * 15, 62 + n // 10 * 15, 13, 13, "full" if n < full else "shape" if n < 100 - bad else "not_yet", 2.5))
        for k, y, h, size, ty in (("full", 62, 56, 40, 33), ("shape", 129, 36, 20, 17), ("not_yet", 174, 36, 20, 17)):
            out += [rect(x + 166, y, 4, h, k, 2), text(x + 182, y + ty, whole(s[k], s["base"]), size, 700),
                    text(x + 183, y + h - (3 if k == "full" else 2), NAMES[k].lower(), 14, cls="s")]
        out += [line(x, 230, x + 334, 230), text(x, 256, f"{NAMES['full']}, by reader", 13, cls="s")]
        for n, (name, v, base) in enumerate(rows[key]):
            y, w = TOP + n * ROW, 400 if n else 700
            out += [text(x, y + 13, name, 14, w), rect(x + 140, y, 146, 16, "track"),
                    rect(x + 140, y, 146 * v / base, 16, "other" if n else "full"), text(x + 334, y + 13, whole(v, base), 14, w, a="end")]
        if len(rows[key]) == 1:
            out.append(text(x, TOP + ROW + 13, "Other readers: not measured yet", 13, cls="s"))
    out += [line(380, 24, 380, end - 20), line(24, end, 736, end),
            text(24, end + 22, "Fully imported: the exact shape with its whole editable history, or a solid that was only a solid in the file.", 12.5, cls="s"),
            text(24, end + 41, "Shape only: the exact solid, but history is lost. Not yet: incomplete, not opened or not checkable.", 12.5, cls="s"),
            "</svg>\n"]
    return "\n".join(out)


README_BLOCK = re.compile(r"(<!-- overview:[^\n]*-->\n).*?(<!-- /overview -->)", re.S)


def readme_block(runs, fruns):
    """The README's picture and the sentences under it that hold a run's numbers."""
    found = {"fusion": last_split("fusion", fruns), "inventor": last_split("inventor", runs)}
    splits = {k: s for k, (_, s) in found.items() if s}
    said = [f"{s['base']:,} real {dict(SYSTEMS)[k]} (run of {day(found[k][0]['date'])})" for k, s in splits.items()]
    out = [f"Measured on {' and '.join(said)} that hold a solid."] if said else []
    a = next((r["assemblies"] for r in reversed(runs) if "assemblies" in r), None)
    if a and a["assemblies"]:
        s = split("assemblies", {"assemblies": a})
        out.append(f"Of {a['assemblies']:,} real Inventor assemblies, {whole(a['exact'], a['assemblies'])} open with every part in its place"
                   + (f"; of the {s['base']:,} that hold a solid, {whole(s['full'], s['base'])} are fully imported, every part included." if s else "."))
    for key, _ in SYSTEMS:
        those = [f"{r['name']} {r['version']} ({day(r['date'])})" for r in readers(key)]
        if those:
            out.append(f"Other {key.capitalize()} readers, by version and day of the test: {', '.join(those)}.")
    out.append("[All test runs](docs/RESULTS.md)")
    return ('<p align="center">\n'
            f'  <img src="docs/img/overview.svg" alt="{html.escape(overview_text(splits))}" width="760">\n'
            '</p>\n\n' + "\n".join(out) + "\n")


def write_overview(runs, fruns):
    """Draw the picture and write the README's block between its markers."""
    svgpng.write_svg(CHART, overview({k: last_split(k, r)[1] for k, r in (("fusion", fruns), ("inventor", runs))}))
    try: text = open(README, encoding="utf-8").read()
    except OSError: return
    new = README_BLOCK.sub(lambda m: m[1] + readme_block(runs, fruns) + m[2], text, count=1)
    if new != text:
        tmp = f"{README}.{os.getpid()}.tmp"
        with open(tmp, "w", encoding="utf-8") as f: f.write(new)
        os.replace(tmp, README)


# What the user gets right of the parts by the check's own verdicts (RESULTS.md "Correct", the
# progress page's run charts). A file with no solid body counts (owner's decision, 2026-11-21).
CORRECT = ["exact", "within_tolerance", "import_only", "no_solid"]


def fusion_release():
    """Where the plugin stands for Fusion: the newest release tag when its plugin.json names the
    Fusion importer (f3d), False when that release does not, None when git cannot say."""
    try:
        tag = subprocess.run(["git", "-C", ROOT, "describe", "--tags", "--abbrev=0", "--match", "v*"],
                             capture_output=True, text=True, timeout=10)
        if tag.returncode != 0:
            return None
        tag = tag.stdout.strip()
        manifest = subprocess.run(["git", "-C", ROOT, "show", f"{tag}:autodesk-import/plugin.json"],
                                  capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.TimeoutExpired):
        return None
    return tag if manifest.returncode == 0 and '"f3d"' in manifest.stdout else False


def fusion_plugin_words(release):
    """fusion_release() in words: whether a user gets Fusion files from the plugin today."""
    if release:
        return f"in the plugin since {release}"
    return "in the plugin from the next release" if release is False else "the plugin's release not known"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("change", nargs="?")
    ap.add_argument("report", nargs="?", default=os.path.join(ROOT, "out", "check-report.json"))
    ap.add_argument("--commit")
    ap.add_argument("--date")
    ap.add_argument("--render", action="store_true", help="only rewrite RESULTS.md, the README's picture and its block from the recorded runs")
    ap.add_argument("--docs", help="the folder of results.json, RESULTS.md and the picture in img/ (default docs/)")
    ap.add_argument("--system", choices=("inventor", "fusion"), default="inventor",
                    help="the system whose run is recorded: fusion reads out/fusion/check-fusion.json and writes docs/results-fusion.json")
    a = ap.parse_args()
    global DATA, TABLE, CHART, FUSION_DATA, README
    if a.docs:
        DATA, TABLE, CHART, FUSION_DATA = (os.path.join(os.path.abspath(a.docs), *f) for f in (["results.json"], ["RESULTS.md"], ["img", "overview.svg"], ["results-fusion.json"]))
        README = os.path.join(os.path.abspath(a.docs), "README.md")      # none there: the project's README stays as it is
    runs = json.load(open(DATA)) if os.path.exists(DATA) else []
    if a.system == "fusion" and not a.render:
        if not a.change:
            ap.error("say what changed since the last run")
        report = a.report if a.report != os.path.join(ROOT, "out", "check-report.json") else os.path.join(ROOT, "out", "fusion", "check-fusion.json")
        counts, sample = measure_fusion(report)
        if sample and not a.docs:
            sys.exit("the report is %s: a sample is not recorded in docs/ (give --docs DIR for a scratch record)" % sample)
        fruns = fusion_runs()
        now = datetime.datetime.now()
        commit = a.commit or subprocess.check_output(["git", "-C", ROOT, "rev-parse", "--short", "HEAD"], text=True).strip()
        run = dict({"run": len(fruns) + 1, "date": a.date or now.date().isoformat(), "time": now.strftime("%H:%M"), "commit": commit, "change": a.change}, **counts)
        fruns.append(run)
        with open(FUSION_DATA, "w") as f:
            json.dump(fruns, f, indent=1)
            f.write("\n")
        print(json.dumps(run))
    elif not a.render:
        if not a.change:
            ap.error("say what changed since the last run")
        commit = a.commit or subprocess.check_output(
            ["git", "-C", ROOT, "rev-parse", "--short", "HEAD"], text=True).strip()
        now = datetime.datetime.now()       # the time the run is recorded (runs 1 to 3 have none)
        run = {"run": len(runs) + 1, "date": a.date or now.date().isoformat(), "time": now.strftime("%H:%M"),
               "commit": commit, "change": a.change}
        run.update(measure(a.report))
        sc = solidcraft_of(a.report)
        if sc: run["solidcraft"] = sc       # tools/release.py verifies a release on this run's version
        blocks = beside(a.report)
        if sampled(a.report, blocks) and not a.docs:
            sys.exit("the report of %s is a sample: a sample is not recorded in docs/ (give --docs DIR for a scratch record)"
                     % " and ".join(sampled(a.report, blocks)))
        run.update(blocks)
        runs.append(run)
        with open(DATA, "w") as f:
            json.dump(runs, f, indent=1)
            f.write("\n")
        print(json.dumps(run))
    render(runs)
    import progress            # the progress page shows the new run
    progress.write(**({"out": os.path.dirname(os.path.abspath(a.report)), "data": DATA} if a.docs else {}))


if __name__ == "__main__":
    main()
