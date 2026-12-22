#!/usr/bin/env python3
"""How the agents' work goes, read from what Claude Code keeps of this project's sessions outside
the repository: their transcripts and its list of the sessions that are open. Nothing is written.

    python3 tools/process.py [--weeks N]

One line for each of the last N weeks (default 6, the newest last):

  work         hours with a model call at least every 45 minutes, and their share of the clock
  at a limit   hours of the stops that began with a model's usage limit
  owner ended  the longest stop that a message of the owner ended, and when it began
  agents       agents started, and how many of them with their model named (CLAUDE.md "Model choice")
  owner        the owner's messages; of them questions for the state, and words to go on
  on days      days with a message of the owner
  fable        the share of the model calls that went to Fable

`at_work()` is what the page shows of the same folders (tools/progress.py): who works now, read
from the end of the newest transcripts only."""
import argparse, datetime, json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAIN = ROOT.split(os.sep + os.path.join('.claude', 'worktrees') + os.sep)[0]        # the main checkout, from a worktree too
HOME = os.environ.get('CLAUDE_CONFIG_DIR') or os.path.join(os.path.expanduser('~'), '.claude')
STOP = 45 * 60                              # seconds with no model call that count as a stop
QUIET = 15 * 60                             # an agent that wrote nothing for so long is shown as silent
GONE = 12 * 3600                            # ... and for so long is taken as ended without its report
LATELY = 10                                 # the finished tasks whose length says how long one takes
TASK = 5 * 60                               # an agent that worked less is no task (a question, a test)
LOOK = 300                                  # the entries from a transcript's end in which its model and last text are looked for
READERS = {'fork', 'Explore', 'Plan', 'claude-code-guide', 'web-fetch', 'statusline-setup'}       # as in agent_model.py
# the owner's questions for the state and words to go on, as typed in this project (the typing errors are theirs)
STATUS = re.compile(r"^(whats? (is )?the (progress|state|status|current state)|what is the (progress|state|current state)|progress\??$|how far"
                    r"|what are you doin|what are ou doing|whats? (is )?(current|next)|what (are|re|is) the (next|current)|what is next"
                    r"|when (is |do |will )?.*(finish|done|release)|when finished|estimate|stimate|estemate|current status|all (going|on track)"
                    r"|still (working|going)|are (you )?still|are you doing|is it going|so all is ok|what have you done|how many runs"
                    r"|rhat are the next|what are thestemated|after this run what|whe (are|do) we|correct %|what is the durrent)")
GO_ON = re.compile(r"^(continue|go( ahead)?$|go$|unpause|continue working|keep (on )?going|go on|ok$|yes,? always keep|always keep"
                   r"|no keep on going|when you are finished go on|continue in|not sure continue|no pause yet)")


# --- the transcripts --------------------------------------------------------------------------

def folders(home=None, main=None):
    """The folders with this project's transcripts: the main checkout's, and one for each
    worktree a session moved into."""
    name = re.sub(r'[^A-Za-z0-9]', '-', main or MAIN)
    base = os.path.join(home or HOME, 'projects')
    try:
        return [os.path.join(base, n) for n in sorted(os.listdir(base)) if n == name or n.startswith(name + '--claude-worktrees-')]
    except OSError:
        return []


def transcripts(home=None, main=None):
    """[(path, True for an agent's)] of every transcript: each session's own and those of its agents."""
    found = []
    for folder in folders(home, main):
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if name.endswith('.jsonl'):
                found.append((path, False))
            elif os.path.isdir(os.path.join(path, 'subagents')):
                found += [(os.path.join(path, 'subagents', a), True) for a in sorted(os.listdir(os.path.join(path, 'subagents')))
                          if a.startswith('agent-') and a.endswith('.jsonl')]
    return found


SAID = re.compile(rb'"type": ?"(?:assistant|user)"')


def spoken(line):
    """A line of a transcript as its entry when the model or somebody spoke in it, else None."""
    if not SAID.search(line):
        return None
    try:
        entry = json.loads(line)
    except ValueError:
        return None
    return entry if isinstance(entry, dict) and entry.get('type') in ('assistant', 'user') and isinstance(entry.get('message'), dict) else None


def when(entry):
    """An entry's moment in this machine's time, None without one."""
    try:
        return datetime.datetime.fromisoformat(entry['timestamp'].replace('Z', '+00:00')).astimezone().replace(tzinfo=None)
    except (KeyError, AttributeError, ValueError, TypeError):
        return None


def blocks(entry, kind):
    content = entry['message'].get('content')
    return [b for b in content if isinstance(b, dict) and b.get('type') == kind] if isinstance(content, list) else []


def words(entry):
    """The text of an entry, on one line."""
    content = entry['message'].get('content')
    return ' '.join((content if isinstance(content, str) else ' '.join(str(b.get('text') or '') for b in blocks(entry, 'text'))).split())


def who(entry):
    """What an entry is: 'call' (the model's answer), 'notice' (the harness's own words in the
    model's place: a usage limit), 'result' (a tool's), 'owner' (typed by the owner), 'event' (a
    task that ended, another session's message), None (nothing said: a command of the program, a
    summary, a turn the owner broke off)."""
    if entry['type'] == 'assistant':
        return 'notice' if entry['message'].get('model') == '<synthetic>' else 'call'
    if blocks(entry, 'tool_result'):
        return 'result'
    if entry.get('isMeta') or entry.get('isCompactSummary') or entry.get('isSidechain'):
        return None
    origin = entry.get('origin')
    if (origin.get('kind') if isinstance(origin, dict) else 'human') != 'human':
        return 'event'
    text = words(entry)
    return 'owner' if text and not text.startswith(('<', '[Request interrupted')) else None


# --- who works now ----------------------------------------------------------------------------

def alive(pid):
    """Whether a process is there (where /proc tells; elsewhere the list of sessions is believed)."""
    return os.path.exists('/proc/%d' % pid) if os.path.isdir('/proc') else True


def first_moment(path):
    """When a transcript began: its first entry, looked for in its first lines."""
    try:
        with open(path, 'rb') as f:
            for _ in range(50):
                line = f.readline(1 << 22)
                if not line: break
                entry = spoken(line)
                if entry and when(entry): return when(entry)
    except OSError:
        pass
    return None


def last_words(path, size=1 << 20):
    """The end of a transcript: {'at': the last entry's moment, 'ended': whether the turn is over
    (an agent's: it handed back), 'model', 'said': the model's last text and 'said_at', 'notice':
    the harness's words when they are the last}. None when nothing is said in its last megabytes.
    The model and its text are looked for in the last LOOK entries only."""
    try:
        with open(path, 'rb') as f:
            f.seek(0, 2)
            whole = f.tell()
            f.seek(max(0, whole - size))
            lines = f.read().split(b'\n')
    except OSError:
        return None
    got = {'at': None, 'ended': False, 'model': '', 'said': '', 'said_at': None, 'notice': ''}
    tool, seen = None, 0
    for line in reversed(lines[1:] if whole > size else lines):
        entry = spoken(line)
        at = entry and when(entry)
        if not at: continue
        seen += 1
        kind = who(entry)
        if got['at'] is None:
            got['at'] = at
            got['ended'] = entry['type'] == 'assistant' and entry['message'].get('stop_reason') in ('end_turn', 'stop_sequence')
            if kind == 'notice': got['notice'] = words(entry)
        if entry['type'] == 'assistant':
            if tool is None and blocks(entry, 'tool_use'): tool = blocks(entry, 'tool_use')[-1].get('name') or ''
            if kind == 'call':
                got['model'] = got['model'] or str(entry['message'].get('model') or '')
                if not got['said'] and words(entry): got['said'], got['said_at'] = words(entry), at
        if got['model'] and got['said'] and tool is not None or seen >= LOOK: break
    if got['at'] is None:
        return last_words(path, size * 8) if size < whole and size < 1 << 25 else None
    got['ended'] = got['ended'] or tool == 'SubagentHandback'
    return got


def session_words(path):
    """A session's end: its own transcript holds much between two answers, so more of it is read."""
    return last_words(path, 1 << 22)


KEPT = {}                                   # (path, what was read): (the file's time and size, the answer): an unchanged file is not read again


def read_once(path, read):
    try:
        mark = (os.path.getmtime(path), os.path.getsize(path))
    except OSError:
        return None
    if KEPT.get((path, read), (None,))[0] != mark:
        KEPT[path, read] = (mark, read(path))
    return KEPT[path, read][1]


def open_sessions(home=None, main=None, alive=alive):
    """Claude Code's own list of the sessions that are open in this checkout or a worktree of it:
    [{'id', 'name', 'state' ('busy': in a turn or with work of its own in the background, 'idle'),
    'since'}], None when the list cannot be read."""
    folder, main = os.path.join(home or HOME, 'sessions'), main or MAIN
    try:
        names = sorted(n for n in os.listdir(folder) if n.endswith('.json'))
    except OSError:
        return None
    found = []
    for name in names:
        try:
            with open(os.path.join(folder, name), encoding='utf-8') as f:
                s = json.load(f)
            cwd, pid = str(s['cwd']), int(s['pid'])
            if cwd != main and not cwd.startswith(main + os.sep) or not alive(pid): continue
            since = s.get('statusUpdatedAt')
            found.append({'id': str(s['sessionId']), 'name': str(s.get('name') or ''), 'state': str(s.get('status') or ''),
                          'since': datetime.datetime.fromtimestamp(since / 1000) if isinstance(since, (int, float)) else None})
        except (OSError, ValueError, KeyError, TypeError, OverflowError):
            continue
    return found


def at_work(now=None, home=None, main=None, alive=alive):
    """Who works on this project now, {} when nothing of it can be read:
    'sessions': the open sessions (open_sessions), each with the end of its transcript
        (last_words); None when Claude Code's list of them cannot be read;
    'agents': the agents that have not handed back, the newest first: {'task', 'model', 'named'
        (False: started with no model named), 'began', 'at' (its last entry), 'silent' (nothing
        for QUIET)}; an agent of a session that is closed, or silent for GONE, is not at work;
    'lately': how long the last finished tasks took, in seconds, the newest first;
    'last': the moment of the newest entry of all."""
    try:
        now = now or datetime.datetime.now()
        paths = transcripts(home, main)
        if not paths: return {}
        def changed(path):
            try: return os.path.getmtime(path)
            except OSError: return 0
        own = {os.path.basename(p)[:-6]: p for p, agent in paths if not agent}
        opened = open_sessions(home, main, alive)
        sessions = opened and [dict(s, **(read_once(own.get(s['id'], ''), session_words) or {})) for s in opened]
        ends = [read_once(p, session_words) for p in sorted(own.values(), key=changed, reverse=True)[:5]]
        last = [end['at'] for end in ends if end]
        agents, lately = [], []
        for path in sorted((p for p, agent in paths if agent), key=changed, reverse=True)[:60]:
            end = read_once(path, last_words)
            if not end: continue
            last.append(end['at'])
            try:
                with open(path[:-6] + '.meta.json', encoding='utf-8') as f:
                    meta = json.load(f)
            except (OSError, ValueError):
                meta = {}
            if not isinstance(meta, dict): meta = {}
            began = read_once(path, first_moment) or end['at']
            quiet = (now - end['at']).total_seconds()
            session = os.path.basename(os.path.dirname(os.path.dirname(path)))
            if not end['ended'] and quiet < GONE and (opened is None or any(s['id'] == session for s in opened)):
                agents.append({'task': str(meta.get('description') or 'an agent'), 'model': end['model'] or str(meta.get('model') or ''),
                               'named': not meta.get('modelNotNamed'), 'began': began, 'at': end['at'], 'silent': quiet >= QUIET})
            elif end['ended'] and meta.get('agentType') not in READERS and (end['at'] - began).total_seconds() >= TASK and len(lately) < LATELY:
                lately.append((end['at'] - began).total_seconds())
        return {'sessions': sessions, 'agents': sorted(agents, key=lambda a: a['began'], reverse=True), 'lately': lately, 'last': max(last, default=None)}
    except Exception:                          # the page is written whatever Claude Code keeps
        return {}


# --- the weeks --------------------------------------------------------------------------------

def read_all(home=None, main=None):
    """Every transcript once: the moments the model wrote, the limit notices' moments, who spoke
    before each of the model's entries ({moment: who()}), the agents started ({id: (when, model
    named)}), the owner's messages [(when, text)] and the model calls {id: (when, model)}."""
    calls, limits, before, agents, owner, asked = [], [], {}, {}, [], {}
    for path, agent in transcripts(home, main):
        last = None
        try:
            f = open(path, 'rb')
        except OSError:
            continue
        with f:
            for line in f:
                entry = spoken(line)
                at = entry and when(entry)
                if not at: continue
                kind = who(entry)
                if kind == 'call':
                    calls.append(at)
                    before[at] = last
                    asked.setdefault(entry['message'].get('id'), (at, str(entry['message'].get('model') or '')))
                    for b in blocks(entry, 'tool_use'):
                        wish = b.get('input') if isinstance(b.get('input'), dict) else {}
                        if b.get('name') in ('Agent', 'Task') and wish.get('subagent_type') not in READERS:
                            agents[b.get('id')] = (at, bool(wish.get('model')))
                elif kind == 'result' and entry.get('toolDenialKind'):          # a hook or the owner refused the call: no agent started
                    for b in blocks(entry, 'tool_result'):
                        agents.pop(b.get('tool_use_id'), None)
                elif kind == 'notice' and not agent and 'limit' in words(entry).lower():
                    limits.append(at)
                elif kind == 'owner' and not agent:
                    owner.append((at, words(entry).lower()))
                if kind: last = kind
    return sorted(calls), sorted(limits), before, agents, sorted(owner), asked


def stops(calls, limits, before, now):
    """The silences of STOP and more between the model calls, and the one up to now:
    [(from, to, 'limit' | 'owner' (their message ended it) | 'other')]."""
    found = []
    for a, b in zip(calls, calls[1:] + [now]):
        if (b - a).total_seconds() < STOP: continue
        limit = any(-120 <= (l - a).total_seconds() <= 900 for l in limits)
        found.append((a, b, 'limit' if limit else 'owner' if before.get(b) == 'owner' else 'other'))
    return found


def weeks(now=None, home=None, main=None, count=6):
    """The numbers of each of the last `count` weeks (Monday to Sunday), the oldest first."""
    now = now or datetime.datetime.now()
    calls, limits, before, agents, owner, asked = read_all(home, main)
    if not calls: return []
    silent = stops(calls, limits, before, now)
    monday = datetime.datetime.combine(now.date() - datetime.timedelta(days=now.weekday()), datetime.time())
    rows = []
    for back in reversed(range(count)):
        start = monday - datetime.timedelta(weeks=back)
        end = min(start + datetime.timedelta(weeks=1), now)
        begun = max(start, calls[0])
        if begun >= end: continue
        inside = lambda at: start <= at < end
        def hours(kind=None):
            return sum((min(b, end) - max(a, begun)).total_seconds() for a, b, k in silent if kind in (None, k) and a < end and b > begun) / 3600
        ended = max(((b - a, a) for a, b, k in silent if k == 'owner' and inside(a)), default=None)
        mine = [text for at, text in owner if inside(at)]
        started = [named for at, named in agents.values() if inside(at)]
        models = [model for at, model in asked.values() if inside(at)]
        clock = (end - begun).total_seconds() / 3600
        rows.append({'week': start.date(), 'clock': clock, 'work': clock - hours(), 'limit': hours('limit'),
                     'owner_ended': ended and (ended[0].total_seconds() / 3600, ended[1]),
                     'agents': len(started), 'named': sum(started), 'messages': len(mine),
                     'status': sum(bool(STATUS.search(t)) for t in mine), 'go_on': sum(bool(GO_ON.search(t)) for t in mine),
                     'days': len({at.date() for at, _ in owner if inside(at)}), 'calls': len(models), 'fable': sum('fable' in m for m in models)})
    return rows


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--weeks', type=int, default=6, metavar='N')
    rows = weeks(count=max(1, ap.parse_args(argv).weeks))
    if not rows:
        print('no transcripts of this project in %s' % os.path.join(HOME, 'projects'))
        return 1
    table = [['week of', 'clock', 'work', 'at a limit', 'owner ended', 'agents (model named)', 'owner (state, go on)', 'on days', 'fable']]
    for r in rows:
        ended = '%.1f h from %s' % (r['owner_ended'][0], r['owner_ended'][1].strftime('%m-%d %H:%M')) if r['owner_ended'] else 'none'
        table.append([str(r['week']), '%.0f h' % r['clock'], '%.0f h, %.0f %%' % (r['work'], 100 * r['work'] / r['clock']), '%.1f h' % r['limit'], ended,
                      '%d (%d)' % (r['agents'], r['named']), '%d (%d, %d)' % (r['messages'], r['status'], r['go_on']), str(r['days']),
                      '%.0f %%' % (100 * r['fable'] / r['calls']) if r['calls'] else ''])
    wide = [max(len(row[i]) for row in table) for i in range(len(table[0]))]
    for row in table:
        print('  '.join(cell.ljust(w) for cell, w in zip(row, wide)).rstrip())
    return 0


if __name__ == '__main__':
    sys.exit(main())
