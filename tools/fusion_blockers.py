#!/usr/bin/env python3
"""What stands in the way of the history of each Fusion component, and what reading one more
thing would free: the order of the next decoding tasks, measured.

usage: python3 tools/fusion_blockers.py [DIR_OR_FILE ...] [--jobs J] [--timeout SECONDS]
                                        [--top N] [--json FILE] [--report CHECK-FUSION.JSON]
                                        [--whole] [--checked FILE] [--answers FILE]

Asks `autodesk2sc FILE --history-blockers` for every Fusion file (default
`corpus/fusion/files`): each placed component with solid bodies, whether the reading gives it a
history, and for one it refuses EVERY reason of the reading, not the first refusal alone
(`fusion_core::history::blockers`: each unread feature kind alone, each check of the sketches'
curves, the first reason of each feature). Reading only, no SolidCraft: a component with no
reason left is a candidate, and SolidCraft's check may still refuse it (`history-differs`,
`history-rebuild`). So every count of components freed is an upper bound.

It prints, short:
  - the components with solid bodies: candidates, base features only, those of designs
    that store no history, refused;
  - each reason: the components (and files) where it is the only one, and those where it is
    one of several;
  - the sets of two and of three reasons that are all that blocks a component;
  - a greedy order: again and again the reason whose reading frees the most components, given
    those taken before, with the smallest file where it is the only reason.
A reason that may only follow from another of its component (a profile of a sketch whose
curves are not read, a body made by a feature that is not read) is not counted as one.

  --jobs J      files at a time (default 6, never more)
  --top N       rows of each table (default 15; 10 for the pairs and triples)
  --json FILE   also writes every component with its reasons
  --report F    a report of tools/check_fusion.py (`check-fusion.json`): says how the reading's
                candidates of that run ended in SolidCraft's check
  --answers F   keeps what the files answered in F, and counts from F when it is there (the
                corpus is then not read again)

--whole (with --report) counts by whole files instead: a file is whole when every component
of it that can have a history holds its checked one. For each file that holds a history it
names everything that keeps it from that, in three classes:
  1. reading: each reason of each refused component, by the step of the plan that reads it
     (STEPS: the rows of docs/STATUS.md "Order of the history work" with their sizes; a reason
     no row names is a step of its own, its size an estimate, marked ~);
  2. the check: a history that is read and that SolidCraft does not build (by what it says of
     each feature), builds as other solids (by the numbers that differ) or was not asked about;
     these are the report's, or those of --checked;
  3. no chain: bodies moved, joined, mirrored or patterned that no feature of their component
     makes (NO_CHAIN), and the forms that stay refused for good (FOR_GOOD): no step listed reads these.
Then each step with the files it alone holds back, and the order: again and again the step
that makes the most files whole for its size, looking up to three steps ahead. Upper bounds:
a history read since the report counts as passing the check.
  --checked F   {file: {"history": the `history` of the importer's NAME.report.json}} of files
                checked since the report: these replace the report's for their files
"""
import collections, itertools, json, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FILES = os.path.join(ROOT, 'corpus', 'fusion', 'files')
sys.path.insert(0, ROOT)
import autodesk2sc
BIN = autodesk2sc.tool_path()
EXTENSIONS = ('.f3d', '.f3z')
FIRST = 'Reading only: a component freed here is a candidate that SolidCraft\'s check may still refuse (an upper bound).'


def files(tops):
    """Every Fusion file under `tops`, sorted (as tools/check_fusion.py finds them)."""
    out = []
    for top in tops:
        if os.path.isfile(top):
            out.append(os.path.abspath(top))
            continue
        for d, dirs, names in os.walk(top, followlinks=True):
            dirs[:] = sorted(x for x in dirs if x != '__MACOSX')
            out += [os.path.join(d, n) for n in sorted(names) if n.lower().endswith(EXTENSIONS) and not n.startswith('._')]
    return sorted(set(out))


def label(path, tops):
    for top in tops:
        if os.path.isdir(top) and os.path.abspath(path).startswith(os.path.abspath(top) + os.sep):
            return os.path.relpath(path, top)
    return os.path.basename(path)


def ask(path, timeout):
    """The components of the file as `--history-blockers` gives them, or (None, why)."""
    try:
        r = subprocess.run([BIN, path, '--history-blockers'], capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None, 'timeout'
    if r.returncode != 0:
        why = (r.stderr.strip().splitlines() or ['exit %d' % r.returncode])[-1]
        return None, why.replace(path + ': ', '')[-120:]
    try:
        return json.loads(r.stdout)['components'], ''
    except (ValueError, KeyError):
        return None, 'no JSON'


def components(answers):
    """The components with solid bodies of `answers` ({file: (bytes, components)}), each as
    (file, bytes, name, outcome, reasons): outcome `read`, `base`, `no-history` or `refused`; reasons the
    set that blocks it (those that only follow from another left out, unless none else)."""
    out = []
    for file, (size, parts) in sorted(answers.items()):
        for c in parts:
            if c.get('bodies', 0) + c.get('left_out', 0) == 0:
                continue
            given = c.get('reasons') or []
            own = [r['reason'] for r in given if not r.get('follows')] or [r['reason'] for r in given]
            out.append((file, size, c.get('name', ''), c['history'], frozenset(own)))
    return out


def singles(parts):
    """By reason: (components where it is the only one, files of those, components where it
    is one of several, the smallest file where it is the only one), most freed first."""
    alone, files_, among, smallest = collections.Counter(), collections.defaultdict(set), collections.Counter(), {}
    for file, size, _, outcome, reasons in parts:
        if outcome != 'refused':
            continue
        for r in reasons:
            if len(reasons) == 1:
                alone[r] += 1
                files_[r].add(file)
                if r not in smallest or (size, file) < smallest[r]:
                    smallest[r] = (size, file)
            else:
                among[r] += 1
    every = set(alone) | set(among)
    rows = [(r, alone[r], len(files_[r]), among[r], smallest.get(r, (0, ''))[1]) for r in every]
    return sorted(rows, key=lambda x: (-x[1], -x[3], x[0]))


def groups(parts, size):
    """The sets of `size` reasons that are all that blocks a component: (reasons, components
    blocked by exactly these, components freed by reading them all), most of the first."""
    sets = collections.Counter(reasons for _, _, _, outcome, reasons in parts if outcome == 'refused')
    rows = []
    for group, exact in sets.items():
        if len(group) != size:
            continue
        freed = sum(n for other, n in sets.items() if other <= group)
        rows.append((tuple(sorted(group)), exact, freed))
    return sorted(rows, key=lambda x: (-x[1], -x[2], x[0]))


def greedy(parts, steps):
    """The order of reading: each step (reason, components it frees given the steps before,
    components freed so far). Among reasons that free as many, the one that is a larger
    share of what is left of the sets it stands in."""
    sets = collections.Counter(reasons for _, _, _, outcome, reasons in parts if outcome == 'refused')
    taken, out, total = set(), [], 0
    for _ in range(steps):
        gain, weight = collections.Counter(), collections.Counter()
        for group, n in sets.items():
            left = group - taken
            for r in left:
                weight[r] += n / len(left)
                if len(left) == 1:
                    gain[r] += n
        if not weight:
            break
        best = min(weight, key=lambda r: (-gain[r], -weight[r], r))
        taken.add(best)
        total += gain[best]
        out.append((best, gain[best], total))
    return out


def ended(report):
    """How the reading's candidates of a run of tools/check_fusion.py ended: a line."""
    counts = collections.Counter()
    for row in report.get('designs') or []:
        history = (row.get('opened') or {}).get('history') or {}
        for c in history.get('components') or []:
            reason = c.get('reason')
            if c.get('outcome') == 'history':
                counts['history kept'] += 1
            elif reason and reason.startswith('history-'):
                counts[reason] += 1
    total = sum(counts.values())
    return 'The last check\'s reading candidates: %d, of them %s' % (total, ', '.join('%d %s' % (n, k) for k, n in counts.most_common()) or 'none')


# --- the count by whole files ---

SIZES = {'small': 1, 'medium': 2, 'large': 4}
# The steps of the plan (docs/STATUS.md "Order of the history work"): name, size, the starts of
# the reasons it reads. The first step that matches a reason has it.
STEPS = [
    ('PCBHole', 'small', ('feature-kind: PCBHole',)),
    ('Profile regions', 'medium', ('profile-curve', 'profile-pieces', 'profile-open', 'profile-regions')),
    ('Mirrors of features, mirrors about a face', 'medium', ('mirror-kind', 'mirror-plane', 'mirror-feature')),
    ('Profiles of faces', 'medium', ('profile-faces',)),
    ('Split', 'medium', ('feature-kind: Split',)),
    ('RemoveBody', 'small', ('feature-kind: RemoveBody',)),
    ('Sketch line subclasses, curves off the plane', 'medium', ('sketch-curve', 'sketch-3d')),
    ('Shell', 'medium', ('feature-kind: Shell', 'shell')),
    ('Chamfers of two distances or an angle, other fillet kinds', 'small', ('chamfer-kind', 'fillet-kind')),
    ('Other hole forms', 'medium', ('hole-position', 'hole-kind', 'hole-layout')),
    ('Patterns of features', 'medium', ('pattern-kind: of features', 'circular-feature')),
    ('Fillets and chamfers with several selections or another layout', 'medium', ('chamfer-selection', 'fillet-selection', 'fillet-header', 'chamfer-header', 'fillet-set', 'fillet-edge', 'chamfer-edge')),
    ('Extents and starts at an object', 'medium', ('extrude-extent', 'extrude-start', 'extrude-sides', 'extrude-taper', 'extrude-operation')),
    ('Components with no extrude, revolve, Box or Cylinder (`no-extrude`)', 'small', ('no-extrude',)),
    ('Patterns along an origin axis', 'medium', ('pattern-direction: an origin axis',)),
    ('Other pattern forms', 'medium', ('pattern-kind', 'pattern-direction', 'circular-kind')),
    ('Other revolve forms', 'small', ('revolve-',)),
    ('Profiles of a sketch text, of single curves, of several sketches', 'medium', ('profile-sketch', 'extrude-thin')),
    ('OffsetFaces of other faces', 'medium', ('offset-faces',)),
    ('Sweep', 'large', ('feature-kind: Sweep', 'sweep-')),
    ('Other Pipes', 'medium', ('pipe-',)),
    ('Tapped holes', 'small', ('hole-tapped',)),
    ('Box and Cylinder with no placement (`primitive-place`)', 'small', ('primitive-place',)),
    ('Modelled threads', 'medium', ('thread-modelled', 'thread-layout')),
    ('ContourFlange (`7AFA0A65`)', 'large', ('feature-kind: 7AFA0A65',)),
    ('Moves and Combines with bodies of another component', 'large',
     ('move-body: bodies of another component', 'combine-component', 'pattern-body: bodies of another component',
      'circular-body: bodies of another component', 'mirror-body: bodies of another component')),
    ('DeleteFace', 'large', ('feature-kind: DeleteFace',)),
    ('MoveFace', 'large', ('feature-kind: MoveFace',)),
    ('Loft', 'large', ('feature-kind: Loft', 'loft-')),
    ('Thicken', 'large', ('thicken-',)),
    ('PasteBodies', 'large', ('feature-kind: PasteBodies',)),
    ('Emboss', 'large', ('feature-kind: Emboss',)),
    ('Draft', 'medium', ('feature-kind: Draft',)),
    ('Scale', 'small', ('feature-kind: Scale',)),
]
# Class 3: a body no feature of its component makes (moved in, a base feature's, one of
# several a feature made, the copy or piece of a mirror, pattern or Split): no step reads these.
# With them a PCBExtrude: its record holds no profile, so no reading gives its body
# (docs/fusion/MAPPING.md "History": it stays refused for good).
NO_CHAIN = ('move-body', 'combine-body', 'remove-body', 'mirror-body', 'pattern-body', 'circular-body', 'bodies-of-another-component',
            'base-feature-body', 'move-kind', 'no-features', 'combine-kind', 'feature-kind: PCBExtrude')
# Forms of a step that stay refused for good: SolidCraft's fillet has no such section, and no
# imitation is wanted (docs/fusion/MAPPING.md "More forms of fillets and chamfers").
FOR_GOOD = ('fillet-kind: tangency weight', 'fillet-kind: chord length')
# The sizes of the reasons no step names: estimates.
ESTIMATES = (('streams', 'large'), ('feature-kind: ComponentFromBodies', 'large'), ('feature-kind: ', 'medium'), ('', 'small'))
READ, CHECK, NONE = 'reading', 'check', 'no chain'
SAYS = 'SolidCraft: '
# What SolidCraft says when it refuses a blend or an offset as such (docs/fusion/REFUSALS.md),
# not for the body before it: a file held by these alone waits for SolidCraft.
REFUSALS = ('larger than the faces beside', 'SMLib fillet', 'SMLib chamfer', 'SMLib offset faces', 'a corner of this kind', 'a fillet corner',
            'narrows to a point', 'no distance tried builds')


def step(reason):
    """(class, name, size, whether the plan lists it) of a reason of the reading."""
    if reason.startswith(FOR_GOOD):
        return NONE, reason, None, False
    for name, size, starts in STEPS:
        if reason.startswith(starts):
            return READ, name, size, True
    if reason.startswith(NO_CHAIN):
        return NONE, reason, None, False
    return READ, reason, next(size for start, size in ESTIMATES if reason.startswith(start)), False


NUMBER = re.compile(r'-?\d+(\.\d+)?(e-?\d+)?')


def said(message):
    """What SolidCraft says against the features of a history it does not build, from the
    importer's message: what it says of each feature, without names, places and numbers (so
    that the same refusal of two files is one). A feature is told from the rest of a sentence
    by the number its name ends in; of what is said of one, the first sentence."""
    start = re.search(r'(the history|in the design|its histories) \(', message or '')
    if not start:
        return []
    text = message[start.end():].rstrip().removesuffix(')')
    if message.startswith('SolidCraft does not build the feature '):
        text = message[len('SolidCraft does not build the feature '):message.index(' of the history (')] + ': ' + text
    feature = r'[A-Z][^;:]*?\d(?: \([^)]*\))?: '
    out = []
    for piece in re.split(r'; (?=%s)' % feature, text):
        words = piece.split(': ', 1)[1] if re.match(feature, piece) else piece
        while re.search(r'\([^()]*\)', words):
            words = re.sub(r'\s*\([^()]*\)', '', words)
        words = re.sub(r'^((invalid input|not supported yet): )+', '', words)
        words = re.sub(r', (at the edge at|limited by the face containing)(?=[:;,]|$)', '', words)
        words = re.sub(r"solid '[^']*'|`[^`]*`", 'NAME', words).split('; ')[0]
        words = re.sub(r'\s+', ' ', NUMBER.sub('N', words)).strip(' :')[:150]
        if words and words not in out:
            out.append(words)
    return out


def checks(report, checked=None):
    """{file: (the verdict of the opened design, [the importer's word on each component with
    solid bodies])} of a report of tools/check_fusion.py; `checked` ({file: {'history': ...}})
    replaces the report's for its files."""
    out = {}
    for row in report.get('designs') or []:
        opened = row.get('opened')
        if opened is not None:
            out[row['file']] = (opened.get('result') or '', (opened.get('history') or {}).get('components'))
    for file, about in (checked or {}).items():
        if about.get('history'):
            out[file] = ('', about['history'].get('components') or [])
    return out


def held(c, about):
    """What holds back the component `c` of the reading, `about` being the check's word on it
    (None: none): (its state, [(class, blocker, size, listed)]). States: `whole` (its
    checked history), `held`, `unchecked` (read, and the check was not asked since), `apart`
    (base features only, or a design that stores no history: nothing to import)."""
    if c['history'] in ('base', 'no-history'):
        return 'apart', []
    if c['history'] == 'refused':
        given = c.get('reasons') or []
        own = [r['reason'] for r in given if not r.get('follows')] or [r['reason'] for r in given] or [c.get('refusal') or 'no reason given']
        return 'held', sorted(set(step(r) for r in own), key=str)
    reason = (about or {}).get('reason') or ''
    if about and about.get('outcome') == 'history' and about.get('checked') is True and not reason:
        return 'whole', []
    if reason == 'history-differs':
        return 'held', [(CHECK, 'differs: ' + (about.get('what') or 'not said'), None, False)]
    if reason in ('history-rebuild', 'history-not-checked'):
        words = said(about.get('message'))
        if words:
            return 'held', [(CHECK, SAYS + w, None, False) for w in words]
        return 'held', [(CHECK, SAYS + 'not kept by the check' if reason == 'history-rebuild' else 'not checked', None, False)]
    if reason.startswith('history-'):
        return 'held', [(CHECK, reason, None, False)]
    return 'unchecked', []


def by_file(answers, known):
    """{file: about} for each file of `answers` that holds a history (a component that is not
    `apart`): `components` (those that can have one), `whole`, `unchecked`, `apart`, and
    `holds`: {(class, blocker): components}. `sizes`: {blocker: (size, listed)} beside it."""
    out, sizes = {}, {}
    for file, (_, parts) in sorted(answers.items()):
        result, said_ = known.get(file, ('', None))
        names, seen = collections.defaultdict(list), collections.Counter()
        for q in said_ or []:
            names[q.get('name', '')].append(q)
        about = {'components': 0, 'whole': 0, 'unchecked': 0, 'apart': 0, 'holds': collections.Counter()}
        for c in parts:
            if c.get('bodies', 0) + c.get('left_out', 0) == 0:
                continue
            name = c.get('name', '')
            seen[name] += 1
            q = names[name][seen[name] - 1] if seen[name] <= len(names[name]) else None
            state, holds = held(c, q)
            if state in about:
                about[state] += 1
            if state == 'apart':
                continue
            about['components'] += 1
            for kind, blocker, size, listed in holds:
                about['holds'][(kind, blocker)] += 1
                sizes[blocker] = (size, listed)
        if result == 'TIMEOUT' and about['components']:
            about['holds'][(CHECK, 'the design was not opened in time')] += about['unchecked']
            about['unchecked'] = 0
        if about['components']:
            out[file] = about
    return out, sizes


def order(sets, sizes, ahead=3):
    """The order of the steps by whole files for the size of the work. `sets`: {frozenset of
    steps: files that are whole once all of them are read}. Again and again the group of up
    to `ahead` steps, all that some file still waits for, that makes the most files whole for
    its summed size; of it the step that alone gains the most for its size is taken, and the
    groups are looked at again. When every file left waits for more steps than that, the step
    that is the largest share of what the files wait for. [(step, files whole by it, so far)]."""
    taken, out, total = set(), [], 0
    cost = lambda group: sum(SIZES[sizes[s]] for s in group)
    while True:
        left = collections.Counter()
        for group, n in sets.items():
            if group - taken:
                left[frozenset(group - taken)] += n
        if not left:
            return out
        gain = lambda group: sum(n for other, n in left.items() if other <= group)
        groups = [g for g in left if len(g) <= ahead]
        if groups:
            best = min(groups, key=lambda g: (-gain(g) / cost(g), cost(g), sorted(g)))
            pick = min(best, key=lambda s: (-left[frozenset([s])] / cost([s]), cost([s]), s))
        else:
            weight = collections.Counter()
            for group, n in left.items():
                for s in group:
                    weight[s] += n / len(group)
            pick = min(weight, key=lambda s: (-weight[s] / cost([s]), s))
        taken.add(pick)
        total += left[frozenset([pick])]
        out.append((pick, left[frozenset([pick])], total))


def whole(files_, sizes):
    """The counts of [`by_file`]'s files: a dict of everything [`whole_text`] prints."""
    rows = collections.defaultdict(lambda: [0, set(), set()])  # (class, blocker): components, files, files it alone holds
    for file, about in files_.items():
        for key, n in about['holds'].items():
            rows[key][0] += n
            rows[key][1].add(file)
            if len(about['holds']) == 1:
                rows[key][2].add(file)
    classes = lambda about: frozenset(kind for kind, _ in about['holds'])
    now = [f for f, a in files_.items() if not a['holds'] and not a['unchecked']]
    unchecked = [f for f, a in files_.items() if not a['holds'] and a['unchecked']]
    by_classes = collections.Counter(classes(a) for a in files_.values() if a['holds'])
    reading = collections.Counter(frozenset(b for _, b in a['holds']) for a in files_.values() if classes(a) == {READ})
    lifted = collections.Counter(frozenset(b for kind, b in a['holds'] if kind == READ) for a in files_.values() if READ in classes(a) and NONE not in classes(a))
    plan = order(reading, {b: s for b, (s, _) in sizes.items() if s})
    also, taken, more = [], set(), len(now) + len(unchecked) + by_classes[frozenset([CHECK])]
    for name, _, _ in plan:
        taken.add(name)
        also.append(more + sum(n for group, n in lifted.items() if group <= taken))
    refusal = lambda blocker: blocker.startswith(SAYS) and any(r in blocker for r in REFUSALS)
    only_solidcraft = [f for f, a in files_.items() if a['holds'] and all(kind == CHECK and refusal(b) for kind, b in a['holds'])]
    listed = sum(n for group, n in reading.items() if all(sizes[b][1] for b in group))
    return {'files': len(files_), 'components': sum(a['components'] for a in files_.values()), 'with_history': sum(a['whole'] for a in files_.values()),
            'unchecked_components': sum(a['unchecked'] for a in files_.values()), 'now': len(now), 'unchecked': len(unchecked),
            'classes': {' + '.join(sorted(k)): n for k, n in by_classes.items()}, 'only_check': by_classes[frozenset([CHECK])],
            'only_solidcraft': len(only_solidcraft), 'listed': len(now) + len(unchecked) + listed, 'at_most': len(now) + len(unchecked) + by_classes[frozenset([READ])],
            'at_most_lifted': len(now) + len(unchecked) + sum(n for k, n in by_classes.items() if NONE not in k),
            'never': sum(n for k, n in by_classes.items() if NONE in k),
            'rows': sorted(((kind, b, n, len(fs), len(alone), min(alone or fs, key=lambda f: (files_[f]['components'], f)))
                            for (kind, b), (n, fs, alone) in rows.items()), key=lambda r: (r[0], -r[3], -r[2], r[1])),
            'order': [(name, sizes[name][0], sizes[name][1], gain, len(now) + len(unchecked) + total, with_check)
                      for (name, gain, total), with_check in zip(plan, also)]}


WHOLE_FIRST = ('By whole files. Upper bounds: a history read since the check counts as passing it, and a step counts as reading every form of its reasons.')


def whole_text(w, unread, top=1000):
    lines = [WHOLE_FIRST, '',
             'Files that hold a history: %d, with %d components that can have one; %d components hold theirs, %d are read and not checked since'
             % (w['files'], w['components'], w['with_history'], w['unchecked_components']),
             'Whole today: %d (and %d more whose last components are read and not checked since)' % (w['now'], w['unchecked'])]
    if unread:
        lines.append('Files not read: %d (%s)' % (len(unread), '; '.join('%s: %s' % tuple(x) for x in unread)))
    lines.append('Held back by: ' + ', '.join('%s %d' % (k, n) for k, n in sorted(w['classes'].items(), key=lambda x: -x[1])))
    lines += ['Whole at most once the reading is complete: %d; with the check\'s refusals lifted too: %d; never, as bodies with no chain stand: %d'
              % (w['at_most'], w['at_most_lifted'], w['never']),
              'Whole once the steps the plan lists are read: %d; the others wait for a step marked ~, the check or a body with no chain' % w['listed'],
              'Held by the check alone: %d, of them by blends and offsets SolidCraft refuses alone: %d' % (w['only_check'], w['only_solidcraft'])]
    names = {READ: '1. Reading (a step no row of the plan names is marked ~, its size an estimate)', CHECK: '2. The check', NONE: '3. Bodies with no chain'}
    for kind in (READ, CHECK, NONE):
        rows = [r for r in w['rows'] if r[0] == kind]
        lines += ['', '%s: components / files / files it alone holds back, the file of the fewest components (of those it alone holds back, if any)' % names[kind]]
        lines += ['  %5d / %4d / %4d  %s  [%s]' % (n, nfiles, alone, b, small) for _, b, n, nfiles, alone, small in rows[:top]]
    lines += ['', 'Order of the reading: whole files gained / whole so far / whole so far were the check\'s refusals lifted too, size, step']
    for n, (name, size, listed, gain, total, lifted) in enumerate(w['order'][:top], 1):
        lines.append('  %2d. %4d / %4d / %4d  %-6s %s%s' % (n, gain, total, lifted, size, '' if listed else '~ ', name))
    return '\n'.join(lines)


def text(parts, unread, nfiles, top=15):
    refused = [p for p in parts if p[3] == 'refused']
    count = lambda outcome: sum(1 for p in parts if p[3] == outcome)
    lines = [FIRST, '',
             'Components with solid bodies: %d in %d files: %d candidates, %d base features only, %d in designs that store no history, %d refused'
             % (len(parts), nfiles, count('read'), count('base'), count('no-history'), len(refused))]
    if unread:
        lines.append('Files not read: %d (%s)' % (len(unread), '; '.join('%s: %s' % x for x in unread[:3]) + (' ...' if len(unread) > 3 else '')))
    by = collections.Counter(len(p[4]) for p in refused)
    lines.append('Refused by 1 reason: %d, by 2: %d, by 3: %d, by more: %d' % (by[1], by[2], by[3], sum(n for k, n in by.items() if k > 3)))
    rows = singles(parts)
    lines += ['', 'Reasons (%d): only reason of components (files) / one of several' % len(rows)]
    lines += ['  %5d (%3d) / %5d  %s' % (alone, nfiles_, among, reason) for reason, alone, nfiles_, among, _ in rows[:top]]
    smallest = {r[0]: r[4] for r in rows}
    for size, name in ((2, 'Pairs'), (3, 'Triples')):
        rows = groups(parts, size)[:min(top, 10)]
        lines += ['', '%s that are all that blocks a component: blocked by exactly these / freed by reading them all' % name]
        lines += ['  %5d / %5d  %s' % (exact, freed, ' + '.join(group)) for group, exact, freed in rows]
    lines += ['', 'Greedy order: freed by the step / freed so far, the reason, the smallest file where it is the only reason']
    for n, (reason, gain, total) in enumerate(greedy(parts, top), 1):
        lines.append('  %2d. %5d / %5d  %s%s' % (n, gain, total, reason, '  [%s]' % smallest[reason] if smallest.get(reason) else ''))
    return '\n'.join(lines)


def main(argv):
    args, opt = list(argv), {'jobs': 6, 'timeout': 300, 'top': 15, 'json': None, 'report': None, 'checked': None, 'answers': None, 'whole': False}
    tops = []
    while args:
        a = args.pop(0)
        if a in ('-h', '--help'):
            print(__doc__)
            return 0
        if a == '--whole':
            opt['whole'] = True
        elif a.startswith('--') and a[2:] in opt:
            if not args:
                sys.exit('%s needs a value' % a)
            value = args.pop(0)
            opt[a[2:]] = value if a in ('--json', '--report', '--checked', '--answers') else int(value)
        elif a.startswith('--'):
            sys.exit('unknown option %s' % a)
        else:
            tops.append(a)
    tops = tops or [FILES]
    if opt['whole'] and not opt['report']:
        sys.exit('--whole needs --report')
    if opt['answers'] and os.path.exists(opt['answers']):
        with open(opt['answers']) as f:
            kept = json.load(f)
        answers, unread, nfiles = {k: tuple(v) for k, v in kept['answers'].items()}, [tuple(x) for x in kept['unread']], kept['files']
    else:
        if not os.path.exists(BIN):
            sys.exit('%s is not built: cargo build --release' % BIN)
        paths = files(tops)
        if not paths:
            sys.exit('no Fusion file under %s' % ', '.join(tops))
        with ThreadPoolExecutor(max_workers=max(1, min(opt['jobs'], 6))) as pool:
            got = list(pool.map(lambda p: ask(p, opt['timeout']), paths))
        answers, unread, nfiles = {}, [], len(paths)
        for path, (parts, why) in zip(paths, got):
            if parts is None:
                unread.append((label(path, tops), why))
            else:
                answers[label(path, tops)] = (os.path.getsize(path), parts)
        if opt['answers']:
            with open(opt['answers'], 'w') as f:
                json.dump({'files': nfiles, 'unread': unread, 'answers': answers}, f)
    if opt['whole']:
        with open(opt['report']) as f:
            report = json.load(f)
        checked = None
        if opt['checked']:
            with open(opt['checked']) as f:
                checked = json.load(f)
        files_, sizes = by_file(answers, checks(report, checked))
        counts = whole(files_, sizes)
        print(whole_text(counts, unread, opt['top'] if '--top' in argv else 1000))
        if opt['json']:
            with open(opt['json'], 'w') as f:
                json.dump({'counts': counts, 'files': {file: dict(a, holds=[[kind, b, n] for (kind, b), n in sorted(a['holds'].items())]) for file, a in files_.items()}}, f, indent=1)
        return 0
    parts = components(answers)
    print(text(parts, unread, nfiles, opt['top']))
    if opt['report']:
        with open(opt['report']) as f:
            print('\n' + ended(json.load(f)))
    if opt['json']:
        with open(opt['json'], 'w') as f:
            json.dump({'files': nfiles, 'unread': unread,
                       'components': [{'file': file, 'name': name, 'history': outcome, 'reasons': sorted(reasons)} for file, _, name, outcome, reasons in parts]}, f, indent=1)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
