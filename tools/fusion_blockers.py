#!/usr/bin/env python3
"""What stands in the way of the history of each Fusion component, and what reading one more
thing would free: the order of the next decoding tasks, measured.

usage: python3 tools/fusion_blockers.py [DIR_OR_FILE ...] [--jobs J] [--timeout SECONDS]
                                        [--top N] [--json FILE] [--report CHECK-FUSION.JSON]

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
"""
import collections, itertools, json, os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FILES = os.path.join(ROOT, 'corpus', 'fusion', 'files')
BIN = os.path.join(ROOT, 'target', 'release', 'autodesk2sc')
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
    args, opt = list(argv), {'jobs': 6, 'timeout': 300, 'top': 15, 'json': None, 'report': None}
    tops = []
    while args:
        a = args.pop(0)
        if a in ('-h', '--help'):
            print(__doc__)
            return 0
        if a.startswith('--') and a[2:] in opt:
            if not args:
                sys.exit('%s needs a value' % a)
            value = args.pop(0)
            opt[a[2:]] = value if a in ('--json', '--report') else int(value)
        elif a.startswith('--'):
            sys.exit('unknown option %s' % a)
        else:
            tops.append(a)
    tops = tops or [FILES]
    if not os.path.exists(BIN):
        sys.exit('%s is not built: cargo build --release' % BIN)
    paths = files(tops)
    if not paths:
        sys.exit('no Fusion file under %s' % ', '.join(tops))
    with ThreadPoolExecutor(max_workers=max(1, min(opt['jobs'], 6))) as pool:
        got = list(pool.map(lambda p: ask(p, opt['timeout']), paths))
    answers, unread = {}, []
    for path, (parts, why) in zip(paths, got):
        if parts is None:
            unread.append((label(path, tops), why))
        else:
            answers[label(path, tops)] = (os.path.getsize(path), parts)
    parts = components(answers)
    print(text(parts, unread, len(paths), opt['top']))
    if opt['report']:
        with open(opt['report']) as f:
            print('\n' + ended(json.load(f)))
    if opt['json']:
        with open(opt['json'], 'w') as f:
            json.dump({'files': len(paths), 'unread': unread,
                       'components': [{'file': file, 'name': name, 'history': outcome, 'reasons': sorted(reasons)} for file, _, name, outcome, reasons in parts]}, f, indent=1)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
