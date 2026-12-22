#!/usr/bin/env python3
"""How the import agent works, as one page of pictures: out/how-it-works.html.

    python3 tools/how_it_works.py             # write the page
    python3 tools/how_it_works.py --open      # the same, and show it in the browser

Four parts: the agent's loop, what keeps it safe, what happens to a file, how far the goal is.

The numbers are read at each call: docs/results.json and docs/results-fusion.json (the last
recorded runs), docs/roadmap.json, docs/releases.json, docs/STATUS.md (what blocks the most, how
far Fusion can get, what waits for the owner) and what `tools/release.py status --hook` says is due.

The sentences are written here, each with its source: a file and words that stand in it. When the
words are gone the rule or the code has changed: the page marks that sentence, the command names it
and ends with exit status 1, and tests/test_how_it_works.py fails. Then read the source again and
put the sentence here right. A rule that is new changes no words here: after a change to "How work
is organised" of CLAUDE.md, look whether the page still says all of it."""
import argparse, datetime, html, json, os, re, subprocess, sys, webbrowser

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import progress, release

ROOT = progress.ROOT
PAGE = os.path.join(progress.OUT, 'how-it-works.html')
e = html.escape

RULES = 'CLAUDE.md'
RELEASE = 'tools/release.py'
CODE, RULE = 'code', 'rule'                  # who holds a guard: a program, or the agent by a written rule

# --- the sentences, each with the file and the words it rests on -----------------------------

# the loop: key -> (title, what happens, file, words)
STEPS = {
    'start': ('Start', 'Reads the rules, the status and the plan. A hook says when a release round is due.',
              '.claude/settings.json', 'tools/release.py\\" status --hook'),
    'pick': ('Pick one task', 'What blocks the most files, or the next step of the plan. One blocker, one fresh agent.',
             RULES, '**One task, one blocker, one fresh agent**'),
    'decode': ('Work out the bytes', 'Studies the smallest file that shows the blocker and writes down what it finds.',
               RULES, 'Format knowledge goes into the system\'s `FORMAT.md` first'),
    'build': ('Write the code', 'From those notes only. What cannot be carried over is reported as a loss.',
              RULES, '(and the conversion rule into `docs/inventor/MAPPING.md`), then implement it'),
    'tests': ('Fast tests', 'All Rust and Python tests, after every change.',
              RULES, '**Small tests on every change:**'),
    'sample': ('A tenth of the files', 'The same real files every time, compared with the run before.',
               RULES, 'the fixed sample (`--percent 10`) of the system whose crate changed'),
    'commit': ('Commit and push', 'One topic per commit, to main. A fix for a GitHub issue goes through a pull request.',
               RULES, 'Push `main` after a commit, also without asking'),
    'full': ('Every file', 'The full run, once per release. Its result is recorded.',
             RULES, '**One full run per release, samples in between**'),
    'verify': ('Release check', 'Refuses when a count fell or the code changed since the full run.',
               RELEASE, 'def evidence(run, sc_installed, sc_supported, entries, changed, accept_drop=None):'),
    'publish': ('Publish', 'GitHub builds the plugin from the tag and makes the release.',
                RULES, 'a release is made only by `tools/release.py publish`'),
}
SESSION = ('the next round starts from the docs, not from the conversation', RULES, '**This file and `docs/` carry the context**')
# what holds for every task, under the picture: (what, file, words)
NOTES = [
    ('Fable decodes new kinds of records, Opus does everything else.', RULES, 'its model named; the hook `tools/agent_model.py` refuses a task agent without one. `fable`:'),
    ('An agent started without naming its model is refused.', '.claude/settings.json', 'tools/agent_model.py'),
    ('A question or a hold stops only the work that needs it. The next step that needs no answer starts at once.', RULES, '**A question or a hold stops only the work that needs it.**'),
]

# the guards: (what it prevents, [(guard, how, who holds it, file, words)])
GUARDS = [
    ('A wrong model for the user', [
        ('History only when it is right', 'The rebuilt part must equal the solid stored in the file, else the user gets that solid.',
         CODE, 'crates/inventor-core/src/oracle.rs', 'Checked::Compared(Verdict::Differs) => Given::ExactBodyDiffers'),
        ('Fusion: decided part by part', 'Each component keeps its history only when it matches. Then the whole design is opened once more.',
         CODE, 'crates/fusion-core/src/selfcheck.rs', 'each built body must stand where the file places its component'),
        ('Losses are named', 'What is not carried over exactly is listed in the import report.',
         RULE, RULES, 'Nothing is dropped silently: whatever is not carried over exactly is a loss item'),
        ('Little access', 'The plugin has one permission: to read the folder of the opened file.',
         CODE, 'autodesk-import/plugin.json', '"permissions": {"input_folder": true},'),
    ]),
    ('The importer getting worse', [
        ('Best results are held', '{starter} chosen parts may never fall below their best result.',
         CODE, 'tests/test_starter.py', 'a part that was exact must stay exact'),
        ('Drops in the sample', 'A result that got worse is looked into before the next task.',
         RULE, RULES, 'a result that fell in it is looked into before the next task'),
        ('No release after a drop', 'Refused when fewer Inventor parts or assemblies are exact than in the last release, unless the reason goes in the notes or the missing ones only ran out of time on a new SolidCraft. Fusion\'s counts are not held.',
         CODE, RELEASE, 'GUARDED = [("parts exact", ("exact",)), ("parts within tolerance", ("within_tolerance",)), ("distinct parts exact", ("distinct_exact",)), ("assemblies exact", ("assemblies", "exact"))]'),
        ('No release of unmeasured code', 'Refused when code changed after the full run.',
         CODE, RELEASE, 'the run must measure the code released'),
        ('Known volumes', 'Two parts calculated by hand go through every route before a release.',
         CODE, RELEASE, 'parts with a hand-calculated volume'),
        ('A clean build', 'GitHub tests and builds on its own machines. No release when that fails.',
         CODE, '.github/workflows/plugin.yml', 'needs: [build, batch, cli]'),
    ]),
    ('Harm to your computer or the project', [
        ('Memory cap', 'Large runs start with a limit of 14 GB, so only the run is ended when it grows too big.',
         RULE, RULES, 'Every run starts in a memory-capped scope of its own'),
        ('Your open designs', 'SolidCraft is used without its window. The running app is not touched.',
         RULE, RULES, 'Do not open or change designs in the running app'),
        ('Your SolidCraft folder', 'The project\'s runs use a SolidCraft of their own and keep their files in a folder of their own.',
         CODE, 'tools/scdata.py', 'os.environ.setdefault("XDG_DATA_HOME"'),
        ('Files from strangers', 'Test files are treated as untrusted when Python runs on them.',
         RULE, RULES, 'Run Python on them with `-I`'),
        ('Files stay private', 'Git ignores the folders with other people\'s files, so they are not published.',
         CODE, '.gitignore', 'corpus/inventor/files/ corpus/fusion/files/'),
        ('Clean work', 'Everything is learned from sample files, never from other programs that read them.',
         RULE, RULES, 'Never read, copy from or search for other programs that read these formats'),
    ]),
]

# (what, file, words)
ALONE = [
    ('Commit, and push to main', RULES, 'Commit at sensible points without asking'),
    ('Open and merge a pull request that fixes a GitHub issue', RULES, 'opens it and merges it itself'),
    ('Publish a release once the release check passes', RULES, 'publishes without asking'),
    ('Take a choice that can be undone, and list it for you', RULES, 'A choice that can be undone is taken and listed there, not asked'),
    ('Move to the newest SolidCraft, once a week', RULES, 'The agent moves to the newest SolidCraft release itself'),
]
ASKS = [
    ('Overwrite history on GitHub (force push)', RULES, 'A force push needs an explicit request each time'),
    ('Write a comment on an issue', RULES, 'A comment on an issue needs the owner\'s word'),
    ('Add an approval step for users', RULES, 'approval step for the user is decided with the owner first'),
    ('Take a choice that cannot be undone', RULES, 'one that cannot waits there for the answer'),
]

# what happens to a file: key -> (title, text, file, words)
FLOW = {
    'file': ('An Autodesk file', 'Holds both the steps that made the design and the finished solid.',
             RULES, 'Every Inventor file contains the exact final body'),
    'history': ('Rebuild the history', 'Sketches, extrudes, holes and so on, built again by SolidCraft.',
                RULES, 'the rebuilt history is compared with those numbers'),
    'solid': ('Read the stored solid', 'Autodesk\'s own result. This is the reference.',
              RULES, '## The reference is the solid stored in the file'),
    'compare': ('Are they the same?', 'Number of bodies, volume, area, size and centre of mass.',
                RULES, 'only when its rebuilt history equals the stored solid in body count, volume, area, bounding box and centre of mass'),
    'same': ('Yes: opens with its history', 'Every step can be edited.',
             RULES, 'the user gets the history only when it equals the stored solid'),
    'differs': ('No: opens as the exact solid', 'Right shape, no editable steps. The report says so.',
                RULES, 'the design gets the exact body as an import feature instead of a wrong model'),
    'unchecked': ('Nothing to compare with', 'Opens with the history, marked as unchecked.',
                  RULES, 'With no reference the history is given unchecked and the report\'s first item'),
}

# plain words for the loss codes of docs/STATUS.md; a code without them is shown as it is
CODES = {
    'sketch-face': 'Sketch placed on a face', 'projection': 'Edges projected into a sketch', 'constraint-kind': 'Kind of sketch constraint',
    'param-formula': 'Parameter formula', 'feature-error': 'Feature not converted', 'feature-kind': 'Kind of feature not supported yet',
    'feature-refused': 'Feature SolidCraft refuses', 'feature-aside': 'Item set aside', 'constraint-mismatch': 'Constraint that does not hold',
    'extrude-extent': 'Where an extrude ends', 'sketch-entity': 'Curve in a sketch',
}


def flat(text):
    return ' '.join(text.split())


class Sources:
    """Looks up the words a sentence rests on; keeps those that are gone in `gone`."""
    def __init__(self, root=ROOT):
        self.root, self.texts, self.gone = root, {}, []

    def line(self, path, words):
        """The line `words` start at in `path` (line breaks do not count), None when they are gone."""
        if path not in self.texts:
            try: self.texts[path] = open(os.path.join(self.root, path), encoding='utf-8').read()
            except OSError: self.texts[path] = ''
        m = re.search(r'\s+'.join(map(re.escape, words.split())), self.texts[path])
        if m: return self.texts[path].count('\n', 0, m.start()) + 1
        if (path, words) not in self.gone: self.gone.append((path, words))
        return None

    def ref(self, path, words):
        """A sentence's source as a link, or the mark that it is gone."""
        n = self.line(path, words)
        if n is None: return f'<span class="gone" title="{e(words)}">source changed: {e(path)}</span>'
        return f'<a class="src" href="../{e(path)}" title="{e(words)}">{e(path)}:{n}</a>'


# --- what is read from the project ------------------------------------------------------------

def rows(path):
    try: return json.load(open(path, encoding='utf-8'))
    except (OSError, ValueError): return []


def status_facts(text):
    """What docs/STATUS.md says in numbers: `ladder` (how many Fusion files can open with their
    whole history at most; how many do is the last run's to say), `next` (the plan's steps with the files each adds) and
    `blockers` (Inventor's loss codes by parts) and `wrong` (what is known to come in wrong). A part that is not found is left out."""
    t, out = flat(text), {}
    find = lambda rx: (lambda m: int(m.group(1)) if m else None)(re.search(rx, t))
    table = re.search(r'^\| Step \| Size \|.*?(?=\n\n|\Z)', text, re.S | re.M)
    steps = []
    for line in (table.group(0).splitlines()[2:] if table else []):
        cells = [c.strip() for c in line.strip('|').split('|')]
        m = re.match(r'\d+\. (.*)', cells[0])
        if m and len(cells) > 3 and cells[2].isdigit() and cells[3].isdigit():
            steps.append((m.group(1).replace('`', '').strip(' ~'), int(cells[2]), int(cells[3])))
    ladder = [('After the steps already listed', steps[-1][2] if steps else None),
              ('Once every kind of record is read', find(r'\*\*At most (\d+) files are whole once the reading is complete')),
              ('And SolidCraft accepts all of it', find(r'(\d+) were SolidCraft to keep every history read')),
              ('Every file that has a history', find(r'files (\d+) hold a history'))]
    if all(n is not None for _, n in ladder): out['ladder'] = ladder
    todo = [(name, gain) for name, gain, _ in steps if not name.startswith('Read since')]
    if todo: out['next'] = todo
    m = re.search(r'\*\*Parts that are not exact\*\*(.*?)(?= - \*\*|$)', t)
    codes = re.findall(r'`([\w-]+)` (\d+)', m.group(1)) if m else []
    if codes: out['blockers'] = [(CODES.get(c, c), int(n)) for c, n in codes]
    m = re.search(r"the loss codes are run (\d+)'s", t)
    if codes and m: out['blockers_run'] = int(m.group(1))
    m = re.search(r'\*\*Known wrong\*\*: (.*?)\.?(?=\n\n|\Z)', text, re.S)      # its paragraph
    if m: out['wrong'] = re.sub(r' \(`[^)]*\)|[`*]', '', flat(m.group(1)))
    return out


def due():
    """What the hook of a session's start says, '' when nothing is due."""
    try:
        return subprocess.run([sys.executable, os.path.join(ROOT, RELEASE), 'status', '--hook'],
                              capture_output=True, text=True, timeout=60, cwd=ROOT).stdout.strip()
    except (OSError, subprocess.TimeoutExpired):
        return ''


def read(root=ROOT):
    """All that the page shows beside its own sentences."""
    at = lambda *p: os.path.join(root, *p)
    try: status = open(at('docs', 'STATUS.md'), encoding='utf-8').read()
    except OSError: status = ''
    return {'inventor': rows(at('docs', 'results.json')), 'fusion': rows(at('docs', 'results-fusion.json')),
            'releases': rows(at('docs', 'releases.json')), 'roadmap': progress.load_roadmap(at('docs', 'roadmap.json')),
            'starter': len((rows(at('tests', 'starter.json')) or {}).get('parts', [])),
            'status': status_facts(status), 'waits': progress.waiting(at('docs', 'STATUS.md')), 'due': due(), 'running': bool(release.busy())}


# --- the pictures -----------------------------------------------------------------------------

def day(iso):
    d = datetime.date.fromisoformat(iso)
    return f'{d.day} {d:%b}'


def box(x, y, w, h, title, text, cls='', tag='', now='', link=''):
    """A box of a picture; its words are HTML, so they wrap by themselves."""
    return (f'<foreignObject x="{x}" y="{y}" width="{w}" height="{h}"><div xmlns="http://www.w3.org/1999/xhtml" class="box {cls}">'
            f'<b>{f"<i>{tag}</i>" if tag else ""}{e(title)}</b><p>{e(text)}</p>{f"<p class=now>{e(now)}</p>" if now else ""}{link}</div></foreignObject>')


def arrow(points, cls='', label='', at=None, anchor='middle'):
    d = 'M' + ' L'.join(f'{x} {y}' for x, y in points)
    head = 'bad' if 'bad' in cls else 'go'
    text = f'<text x="{at[0]}" y="{at[1]}" text-anchor="{anchor}" class="{cls}">{e(label)}</text>' if label else ''
    return f'<path d="{d}" class="wire {cls}" marker-end="url(#{head})"/>{text}'


def svg(w, h, label, *parts):
    heads = ''.join(f'<marker id="{i}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto-start-reverse">'
                    f'<path d="M0 0L8 4L0 8z" class="head {i}"/></marker>' for i in ('go', 'bad'))
    return f'<div class="wide"><svg viewBox="0 0 {w} {h}" class="flow" role="img" aria-label="{e(label)}"><defs>{heads}</defs>{"".join(parts)}</svg></div>'


def loop(d, src):
    """The agent's loop: a task's round above, the release round below."""
    W, H, X, Y = 235, 134, (10, 288, 566, 844), (10, 202, 394)
    where = {'start': (0, 0), 'pick': (1, 0), 'decode': (2, 0), 'build': (3, 0), 'tests': (3, 1), 'sample': (2, 1), 'commit': (1, 1),
             'full': (1, 2), 'verify': (2, 2), 'publish': (3, 2)}
    now = {}
    active = next((name for name, at in progress.summary(d['roadmap']) if ' of ' in at), '')
    if active: now['pick'] = 'Now: ' + active
    runs = [f'{name} {d[key][-1]["run"]}, {day(d[key][-1]["date"])}' for name, key in (('Inventor', 'inventor'), ('Fusion', 'fusion')) if d[key]]
    if runs: now['full'] = 'Last: ' + '; '.join(runs)
    if d['releases']: now['publish'] = f'Last: {d["releases"][-1]["version"]}, {day(d["releases"][-1]["date"])}'
    parts, tag = [], 0
    for key, (c, r) in where.items():
        title, text, path, words = STEPS[key]
        tag += 1
        gate = key in ('tests', 'sample', 'verify')
        parts.append(box(X[c], Y[r], W, H, title, text, 'gate' if gate else '', str(tag), now.get(key, ''), src.ref(path, words)))
    mid = lambda c: X[c] + W / 2
    for c in (0, 1, 2): parts.append(arrow([(X[c] + W, Y[0] + 67), (X[c + 1] - 2, Y[0] + 67)]))
    parts += [arrow([(mid(3) + 50, Y[0] + H), (mid(3) + 50, Y[1] - 2)]),
              arrow([(X[3], Y[1] + 67), (X[2] + W + 2, Y[1] + 67)]), arrow([(X[2], Y[1] + 67), (X[1] + W + 2, Y[1] + 67)]),
              arrow([(mid(1), Y[1]), (mid(1), Y[0] + H + 2)], label='next task', at=(mid(1) + 8, 177), anchor='start'),
              arrow([(mid(3) - 50, Y[1]), (mid(3) - 50, Y[0] + H + 2)], 'bad'),
              f'<path d="M{mid(2)} {Y[1]} L{mid(2)} 173 L{mid(3) - 50} 173" class="wire bad"/>',
              f'<text x="{mid(2) + 8}" y="166" class="bad">worse or failing: back to the code</text>',
              arrow([(mid(1), Y[1] + H), (mid(1), Y[2] - 2)], label='when users would notice', at=(mid(1) + 8, 369), anchor='start'),
              arrow([(X[1] + W, Y[2] + 67), (X[2] - 2, Y[2] + 67)]), arrow([(X[2] + W, Y[2] + 67), (X[3] - 2, Y[2] + 67)]),
              arrow([(mid(2), Y[2] + H), (mid(2), 552), (mid(1), 552), (mid(1), Y[2] + H + 2)], 'bad', 'refused: fix it, run again', ((mid(1) + mid(2)) / 2, 546)),
              arrow([(mid(3), Y[2] + H), (mid(3), 578), (mid(0), 578), (mid(0), Y[0] + H + 2)], label=SESSION[0], at=(mid(0) + 8, 572), anchor='start')]
    src.line(*SESSION[1:])
    return svg(1089, 588, 'The agent\'s loop: ' + ', '.join(s[0].lower() for s in STEPS.values()), *parts)


def file_flow(src):
    f = lambda key, x, y, w, h, cls='': box(x, y, w, h, FLOW[key][0], FLOW[key][1], cls, link=src.ref(*FLOW[key][2:]))
    return svg(1089, 380, 'What happens to a file: its history is rebuilt and compared with the solid stored in it',
               f('file', 10, 135, 205, 110), f('history', 275, 40, 215, 110), f('solid', 275, 230, 215, 110), f('compare', 550, 135, 215, 110, 'gate'),
               f('same', 844, 8, 235, 110, 'k1'), f('differs', 844, 135, 235, 110, 'k2'), f('unchecked', 844, 262, 235, 110, 'k3'),
               arrow([(215, 180), (245, 180), (245, 95), (273, 95)]), arrow([(215, 200), (245, 200), (245, 285), (273, 285)]),
               arrow([(490, 95), (520, 95), (520, 180), (548, 180)]), arrow([(490, 285), (520, 285), (520, 200), (548, 200)]),
               arrow([(765, 180), (804, 180), (804, 63), (842, 63)]), arrow([(765, 190), (842, 190)]), arrow([(765, 200), (804, 200), (804, 317), (842, 317)]))


def bar(title, total, noun, parts):
    """One stacked bar with every part named and counted under it: (class, name, count)."""
    seen = [p for p in parts if p[2]]
    return (f'<h3>{e(title)} <span class="dim">{total:,} {e(noun)}</span></h3><div class="stack">'
            + ''.join(f'<span class="{c}" style="flex:{n}" title="{e(name)}: {n:,} ({progress.share(n, total)})"></span>' for c, name, n in seen)
            + '</div><ul class="names">' + ''.join(f'<li><i class="{c}"></i>{e(name)} <b>{n:,}</b> <span class="dim">{progress.share(n, total)}</span></li>' for c, name, n in seen) + '</ul>')


def outcome_bars(d):
    out = []
    if d['inventor'] and d['inventor'][-1].get('plugin'):
        r = d['inventor'][-1]; p = r['plugin']
        out.append(bar('Inventor parts', r['parts'], f'parts, run {r["run"]}', [
            ('k1', 'with their history', p['history']), ('k0', 'only brought-in bodies, nothing to rebuild', p['import_only']),
            ('k2', 'exact solid instead', p['exact_body']), ('k3', 'history, unchecked', p['history_unchecked']), ('k9', 'no result', p.get('not_known', 0))]))
    if d['fusion'] and d['fusion'][-1].get('history'):
        r = d['fusion'][-1]; h = r['history']
        out.append(bar('Fusion files', r['files'], f'files, run {r["run"]}', [
            ('k1', 'with their whole history', h['whole']), ('k1b', 'history for some components', h['partly']),
            ('k2', 'no checked history yet: exact solids, or no result', r['files'] - h['whole'] - h['partly'])]))
    return ''.join(out)


def bars(items, unit, first=False):
    """Bars of one kind on one scale, each with its number at its end."""
    top = max(n for _, n in items)
    return '<table class="bars">' + ''.join(
        f'<tr{" class=first" if first and i == 0 else ""}><th scope="row">{e(name)}</th><td title="{e(name)}: {n:,} {unit}"><span style="width:calc((100% - 4.5em)*{n / top:.4f})"></span><b>{n:,}</b></td></tr>'
        for i, (name, n) in enumerate(items)) + '</table>'


def goal(d):
    """How far the goal is: each system's share with its history by run, what it can reach, what comes next."""
    out, s = [], d['status']
    inv = [r for r in d['inventor'] if r.get('plugin')]
    fus = [r for r in d['fusion'] if r.get('history')]
    tiles = []
    if inv:
        r = inv[-1]; v = [100 * x['plugin']['history'] / x['parts'] for x in inv]
        tiles.append(f'<div><h3>Inventor: parts that open with their history</h3><p class="big">{v[-1]:.1f} %</p><p class="dim">{r["plugin"]["history"]:,} of {r["parts"]:,} parts, run {r["run"]}</p>'
                     + progress.chart(inv, [('correct', 'with history', v)], 'Share of Inventor parts that open with their history', 200) + '</div>')
    if fus:
        r = fus[-1]; v = [100 * x['history']['whole'] / x['files'] for x in fus]
        tiles.append(f'<div><h3>Fusion: files that open with their whole history</h3><p class="big">{v[-1]:.1f} %</p><p class="dim">{r["history"]["whole"]:,} of {r["files"]:,} files, run {r["run"]}</p>'
                     + progress.chart(fus, [('correct', 'whole history', v)], 'Share of Fusion files that open with their whole history', 200, lambda x: x['files']) + '</div>')
    if tiles:
        out.append(f'<section><div class="two">{"".join(tiles)}</div><p class="dim">By run. Each scale fits its own numbers. A dashed line marks files added to the test set: the shares on its two sides are of different sets.</p></section>')
    cards = []
    if 'ladder' in s:
        reached = [(f'In run {fus[-1]["run"]}', fus[-1]['history']['whole'])] if fus else []
        cards.append('<div><h3>How far Fusion can get</h3><p class="dim">Files with their whole history'
                     + (': the last run, then upper limits.' if reached else '. All are upper limits.') + '</p>' + bars(reached + s['ladder'], 'files', bool(reached)) + '</div>')
    if 'next' in s:
        n, most = len(s['next']), 8
        cards.append(f'<div><h3>Fusion\'s next steps, in planned order</h3><p class="dim">Files each step can add at most.{f" The first {most} of {n} steps." if n > most else ""}</p>' + bars(s['next'][:most], 'files') + '</div>')
    if 'blockers' in s:
        cards.append('<div><h3>What holds Inventor parts back</h3><p class="dim">Parts that name this loss' + (f', counted in run {s["blockers_run"]}' if 'blockers_run' in s else '') + '. One part can name several.</p>' + bars(s['blockers'][:7], 'parts') + '</div>')
    plan = ''.join(f'<li class="{"done" if at == "done" else "on" if " of " in at else ""}"><span>{e(name)}</span><em>{e(at)}</em></li>' for name, at in progress.summary(d['roadmap']))
    cards.append(f'<div><h3>The plan</h3><p class="dim">In the order it is delivered.</p><ol class="plan">{plan}</ol></div>')
    out.append(f'<section><div class="two">{"".join(cards)}</div></section>')
    return ''.join(out)


def guards(d, src):
    held = [g[2] for _, group in GUARDS for g in group]
    mark = {CODE: '<span class="by code">Code</span>', RULE: '<span class="by rule">Rule</span>'}
    groups = ''.join(
        f'<div><h3>{e(title)}</h3><ul class="guards">'
        + ''.join(f'<li>{mark[by]}<div><b>{e(name)}</b><p>{e(how.replace("{starter}", str(d["starter"])))}</p>{src.ref(path, words)}</div></li>' for name, how, by, path, words in group)
        + '</ul></div>' for title, group in GUARDS)
    who = lambda items: ''.join(f'<li><b>{e(what)}</b>{src.ref(path, words)}</li>' for what, path, words in items)
    return (f'<section><p class="lead"><span class="by code">Code</span> A program holds it: {held.count(CODE)} of {len(held)}. '
            f'<span class="by rule">Rule</span> Written down for the agent to follow, nothing else stops it: {held.count(RULE)}. '
            f'The agent writes the code too. If it changed one of these programs, the commits would show it.</p><div class="three">{groups}</div></section>'
            f'<section><div class="two"><div><h3>The agent does this without asking</h3><ul class="who">{who(ALONE)}</ul></div>'
            f'<div><h3>The agent asks you first</h3><ul class="who">{who(ASKS)}</ul></div></div><p class="dim">Both lists are written rules.</p></section>')


CSS = progress.CSS + """
:root{--k1:#199e70;--k2:#3987e5;--k3:#c98500;--k0:#5d636c;--k9:#3a3f47}
main{max-width:1130px}h1{font-size:1.5rem}main>h2{font-size:1.1rem;margin:38px 0 0}main>h2+p{color:var(--dim);margin:4px 0 0;max-width:75ch}
section{padding:20px;margin-top:12px}h3{margin-bottom:2px}section>h3{margin-top:0;gap:.6em}section>.names+h3{margin-top:22px}
.intro{color:var(--dim);max-width:75ch;margin-top:6px}.intro b{color:var(--ink);font-weight:600}
.state-now{list-style:none;display:flex;flex-wrap:wrap;gap:6px 28px;margin:14px 0 0;padding:0;font-size:.85rem;color:var(--dim)}.state-now b{color:var(--ink);font-weight:600}
.alert{border-left:3px solid var(--note);padding:10px 16px;font-size:.85rem}.alert.bad{border-color:var(--down)}.alert code{color:var(--ink)}.alert ul{margin:4px 0 0;padding-left:1.2em}.alert li{padding:2px 0}
.notes{margin:12px 0 0;padding-left:1.2em;font-size:.84rem;color:var(--dim)}.notes li{padding:2px 0}
.wide{overflow-x:auto}.flow{display:block;width:100%;min-width:900px}
.box{box-sizing:border-box;height:100%;background:var(--raise);border:1px solid var(--line);border-radius:6px;padding:9px 12px;font-size:12.5px;line-height:1.35;color:var(--dim);display:flex;flex-direction:column}
.box b{color:var(--ink);font-size:14px;font-weight:600;margin-bottom:3px}.box p{margin:0}.box .now{color:var(--ink);margin-top:3px}.box .src,.box .gone{margin-top:auto;font-size:10.5px}
.box b i{font-style:normal;color:var(--faint);margin-right:7px;font-variant-numeric:tabular-nums}
.box.gate{border:2px solid var(--accent)}.box.k1,.box.k2,.box.k3{border-left:4px solid var(--c)}
.k1{--c:var(--k1)}.k1b{--c:color-mix(in srgb,var(--k1) 50%,var(--card))}.k2{--c:var(--k2)}.k3{--c:var(--k3)}.k0{--c:var(--k0)}.k9{--c:var(--k9)}
.wire{fill:none;stroke:var(--faint);stroke-width:1.5}.wire.bad{stroke:var(--down);stroke-dasharray:4 4}.head{fill:var(--faint)}.head.bad{fill:var(--down)}
.flow text{fill:var(--dim);font-size:12px}
.src{color:var(--faint);font-size:.72rem;overflow-wrap:anywhere}.src:hover{color:var(--ink)}.gone{color:var(--down);font-size:.72rem;font-weight:600}
.key-line{font-size:.8rem;color:var(--dim);margin-top:10px}.key-line i{display:inline-block;width:14px;height:10px;border:2px solid var(--accent);border-radius:3px;margin:0 7px -1px 0}
.lead{font-size:.88rem;color:var(--dim);margin:0 0 18px}.two,.three{display:grid;gap:28px 36px;grid-template-columns:repeat(2,minmax(0,1fr))}.three{grid-template-columns:repeat(3,minmax(0,1fr))}
.by{display:inline-block;font-size:.7rem;font-weight:600;border-radius:3px;padding:1px 7px;border:1px solid var(--accent);color:var(--ink);text-align:center}.by.code{background:color-mix(in srgb,var(--accent) 28%,transparent)}.by.rule{border-style:dashed;border-color:var(--faint);color:var(--dim)}
.guards,.who{list-style:none;margin:10px 0 0;padding:0;font-size:.84rem}.guards li{display:grid;grid-template-columns:3.6em 1fr;gap:10px;align-items:start;padding:9px 0;border-top:1px solid var(--line)}
.guards p{color:var(--dim);margin:1px 0}.guards b,.who b{font-weight:600}.who li{padding:8px 0;border-top:1px solid var(--line)}.who .src,.who .gone{display:block}
.stack{display:flex;gap:2px;height:18px;margin:8px 0}.stack span,.names i{background:var(--c)}.stack span{min-width:2px}.stack span:first-child{border-radius:4px 0 0 4px}.stack span:last-child{border-radius:0 4px 4px 0}
.names{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;gap:4px 22px;font-size:.82rem;color:var(--dim)}.names i{display:inline-block;width:10px;height:10px;border-radius:2px;margin-right:7px}.names b{color:var(--ink);font-weight:600}
.big{font-size:2.2rem;font-weight:600;letter-spacing:-.02em;line-height:1.1;margin:8px 0 0}.two .chart{margin:18px 0 0 36px;width:calc(100% - 36px)}.two .chart .grid+text{transform:translateX(-36px)}
.bars{margin-top:8px}.bars th{font-size:.82rem;font-weight:400;text-transform:none;letter-spacing:0;text-align:left;white-space:normal;color:var(--dim);width:46%;border:0;padding:4px 10px 4px 0;vertical-align:middle}
.bars td{border:0;padding:4px 0;text-align:left;vertical-align:middle}.bars td span{display:inline-block;height:12px;min-width:2px;border-radius:0 4px 4px 0;background:var(--k2);vertical-align:middle}.bars b{font-weight:600;margin-left:8px;font-size:.82rem}
.bars .first td span{background:var(--k1)}.bars .first th{color:var(--ink)}
.plan{margin:10px 0 0;padding-left:1.6em;font-size:.84rem;color:var(--faint)}.plan li{padding:4px 0}.plan li>span{color:var(--dim)}.plan em{font-style:normal;float:right}.plan .on>span,.plan .on em{color:var(--ink);font-weight:600}
@media (max-width:820px){.two,.three{grid-template-columns:minmax(0,1fr)}}
"""


def page(d, src, now):
    pictures = loop(d, src), guards(d, src), file_flow(src)       # they find the sources that are gone
    notes = ''.join(f'<li>{e(what)} {src.ref(path, words)}</li>' for what, path, words in NOTES)
    alerts = ''
    if src.gone:
        alerts += (f'<section class="alert bad"><b>{len(src.gone)} sentence{"s" if len(src.gone) > 1 else ""} on this page may be out of date.</b> The words they rest on are gone from '
                   + ', '.join(sorted({f'<code>{e(p)}</code>' for p, _ in src.gone})) + '. They are marked below.</section>')
    if d['due']: alerts += f'<section class="alert"><b>Due now.</b> {e(d["due"])}</section>'
    if d['waits']:
        alerts += ('<section class="alert"><b>Waits for you.</b><ul>' + ''.join(f'<li>{e(q)}{"" if q[-1:] in ".?!" else "."}{f" <span class=dim>{e(rest)}</span>" if rest else ""}</li>' for q, rest in d['waits']) + '</ul></section>')
    state = [('Test run', 'one is going now' if d['running'] else 'none is going')]
    if d['releases']: state.append(('Last release', f'{d["releases"][-1]["version"]} for SolidCraft {d["releases"][-1]["solidcraft"]}, {day(d["releases"][-1]["date"])}'))
    wrong = f'<section class="alert"><b>Known wrong today.</b> {e(d["status"]["wrong"])}.</section>' if 'wrong' in d['status'] else ''
    return ('<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><meta name="color-scheme" content="dark">'
            f'{progress.FAVICON}<title>How the import agent works</title><style>{CSS}</style><main><h1>How the import agent works</h1>'
            '<p class="intro">A coding agent works on this project for days at a time. <b>Its goal: Inventor and Fusion files open in SolidCraft with as much of their editable history as possible, and never as a wrong model.</b></p>'
            f'<ul class="state-now">{"".join(f"<li>{e(k)}: <b>{e(v)}</b></li>" for k, v in state)}<li><a href="progress.html">Progress page</a></li></ul>{alerts}'
            f'<h2>The loop</h2><p>One small task after another. When enough has changed for users to notice, a release.</p><section>{pictures[0]}<p class="key-line"><i></i>A check: the work goes on only when it passes.</p><ul class="notes">{notes}</ul></section>'
            f'<h2>What keeps it safe</h2><p>What stops a mistake, and who stops it.</p>{pictures[1]}'
            f'<h2>What happens to a file</h2><p>The file brings its own answer, so every rebuilt history can be checked without Inventor or Fusion.</p><section>{pictures[2]}</section>{wrong}<section>{outcome_bars(d)}</section>'
            f'<h2>How far the goal is</h2><p>Inventor and Fusion are counted apart.</p>{goal(d)}'
            f'<footer>Written {now:%Y-%m-%d %H:%M} by <code>python3 tools/how_it_works.py</code>. Run it again to update this page.</footer></main></html>')


def missing(d):
    """The parts of docs/STATUS.md the page could not read, by name."""
    names = {'ladder': 'how far Fusion can get', 'next': "Fusion's next steps", 'blockers': 'what holds Inventor parts back'}
    return [name for key, name in names.items() if key not in d['status']] + (['what waits for the owner'] if d['waits'] is None else [])


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--out', default=PAGE, help='the page to write (default out/how-it-works.html)')
    ap.add_argument('--open', action='store_true', help='show the page in the browser')
    a = ap.parse_args(argv)
    d, src = read(), Sources()
    text = page(d, src, datetime.datetime.now())
    path = os.path.abspath(a.out)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8') as f: f.write(text)
    print(path)
    for p, words in src.gone: print(f'out of date: {p} no longer says "{words}"', file=sys.stderr)
    for name in missing(d): print(f'left out: docs/STATUS.md no longer gives "{name}" in the form this script reads', file=sys.stderr)
    if a.open: webbrowser.open('file://' + path)
    return 1 if src.gone or missing(d) else 0


if __name__ == '__main__':
    sys.exit(main())
