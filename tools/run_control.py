"""How many files a corpus run checks at once, changed while it runs: the gates a run's work goes
through (Gate, Pool), the run's side of the slider (Run) and the side that asks and looks (ask, view).

Two files lie in the run's own output folder (out/ for Inventor, out/fusion/ for Fusion, --out DIR):
- run-control.json, the wish: {"run": the run it is for, "jobs": 0 to 6, "id": its own}. Written by
  the page's server (tools/progress.py --serve) and `tools/corpus.py jobs N`, read by the run once a
  second and before each start.
- run-state.json, what the run itself reports: the page and the terminal show that, never the wish.

The number of a stage (number()):
- without a wish: --jobs when it was given, also above the stage's ceiling (the log says so);
  else the tool's default, at most the ceiling;
- with a wish: the wish, at most the ceiling; in --only-timeouts with --jobs N at most N too.
A wish holds for the run it was made for, through all its stages, and for no other run.
Lowered, what runs finishes and nothing starts until the count is down; 0 is a pause."""
import collections, contextlib, datetime, fcntl, json, os, secrets, threading, time
from concurrent.futures import ThreadPoolExecutor

MOST = 6                     # the largest wish: the owner's limit of cores
# The most files at once a wish gives in each stage; above these the run reached its memory cap
CEILINGS = {'parts': 6, 'assemblies': 4, 'designs': 6, 'opened': 6, 'opened, plugin': 2}
NOUNS = {'parts': 'parts', 'assemblies': 'assemblies', 'designs': 'designs', 'opened': 'files opened as designs', 'opened, plugin': 'files with the plugin stage'}
WISH, STATE, LOCK = 'run-control.json', 'run-state.json', 'run-state.lock'
EVERY = 1.0                  # seconds between two looks at the wish
BEAT = 3.0                   # the state is written at least this often while the run lives
STALE = 30                   # a live process whose state is older does not answer
LARGEST = 1 << 16            # bytes of a file of ours; a larger one is not read


class Closed(BaseException):
    """The gate was closed while waiting (the run is being ended); never a file's verdict."""


class Gate:
    """At most `limit` holders at a time, first come first served; the limit can change while some
    wait and some hold. `before` is called without any lock held before each admission."""
    def __init__(self, limit, before=None):
        self.cond, self.limit, self.before = threading.Condition(), limit, before
        self.running, self.waiting, self.closed = 0, collections.deque(), False

    def _turn(self, me):
        if self.closed: raise Closed()
        return self.waiting[0] is me and self.running < self.limit

    def acquire(self):
        me = object()
        with self.cond: self.waiting.append(me)
        try:
            while True:
                with self.cond:
                    while not self._turn(me): self.cond.wait()
                if self.before: self.before()      # may lower the limit: asked again below
                with self.cond:
                    if self._turn(me): self.running += 1; return
        finally:
            with self.cond: self.waiting.remove(me); self.cond.notify_all()

    def release(self):
        with self.cond:
            if not self.running: raise ValueError('released more often than acquired')
            self.running -= 1; self.cond.notify_all()

    def set_limit(self, limit):
        with self.cond: self.limit = limit; self.cond.notify_all()

    def close(self):
        with self.cond: self.closed = True; self.cond.notify_all()

    def __enter__(self): self.acquire(); return self

    def __exit__(self, *_): self.release()


class Pool:
    """Threads that only wait for child processes; how many work at a time is the gate's. Ended by
    an exception (Ctrl+C), the gates are closed, so that a paused run ends too."""
    def __init__(self, threads, gates): self.threads, self.gates = threads, gates

    def __enter__(self): self.pool = ThreadPoolExecutor(self.threads); return self

    def map(self, work, items, gate):
        """[work(item)] in the order of `items`, each in its place at `gate`."""
        def one(item):
            with gate: return work(item)
        try: return list(self.pool.map(one, items))
        except BaseException:
            for g in self.gates: g.close()
            raise

    def __exit__(self, *_): self.pool.shutdown()


def number(jobs, default, ceiling, wish, timeouts=False):
    """(how many at a time, the most a wish gives). `jobs`: --jobs, or None when it was not given."""
    most = min(ceiling, jobs) if timeouts and jobs else ceiling
    if wish is not None: return min(wish, most), most
    return (jobs if jobs else min(default, ceiling)), most


# --- the files -------------------------------------------------------------------------------

def write_json(path, value, sync=False):
    """Written whole or not at all, also with several writers at once: the last one stays."""
    tmp = '%s.%d.%s.tmp' % (path, os.getpid(), secrets.token_hex(4))
    try:
        with open(tmp, 'w', encoding='utf-8') as f:
            json.dump(value, f)
            if sync: f.flush(); os.fsync(f.fileno())
        os.replace(tmp, path)
    except BaseException:
        with contextlib.suppress(OSError): os.remove(tmp)
        raise


def read_json(path):
    """The object in `path`; ValueError (why) when it holds none."""
    with open(path, 'rb') as f: data = f.read(LARGEST + 1)
    if len(data) > LARGEST: raise ValueError('is too large')
    try: got = json.loads(data.decode('utf-8'))
    except (ValueError, RecursionError): raise ValueError('is not valid JSON') from None
    if not isinstance(got, dict): raise ValueError('holds no object')
    return got


def valid(jobs):
    """Whether `jobs` is a wish: an integer (True is none, 2.0 is none) from 0 to MOST."""
    return type(jobs) is int and 0 <= jobs <= MOST


def read_wish(folder):
    """The wish in `folder`, or None without a file; ValueError (why) when it cannot be used."""
    try: got = read_json(os.path.join(folder, WISH))
    except FileNotFoundError: return None
    except OSError as e: raise ValueError('cannot be read (%s)' % (e.strerror or e)) from None
    if not all(isinstance(got.get(k), str) and got[k] for k in ('run', 'id')): raise ValueError('names no run')
    if not valid(got.get('jobs')): raise ValueError('holds no whole number from 0 to %d' % MOST)
    return got


def born(pid):
    """When the process started, in the kernel's ticks: tells it from a later one of the same number (None: not known)."""
    try:
        with open('/proc/%d/stat' % pid, encoding='utf-8', errors='replace') as f: return int(f.read().rpartition(')')[2].split()[19])
    except (OSError, ValueError, IndexError): return None


def alive(pid, started):
    try: os.kill(pid, 0)
    except ProcessLookupError: return False
    except PermissionError: pass
    return started is None or born(pid) == started


# --- the run's side --------------------------------------------------------------------------

now = lambda: datetime.datetime.now().isoformat(timespec='seconds')


class Run:
    """A run's number of files at a time. `with Run() as control:` around the whole run; begin()
    once its folder is known, stage() for each stage, its header into the log, then speak().
    `files` is the gate of the files being checked, `slots` that of the processes of the
    assemblies' Checker: a file waits for slots, a process never waits for either."""
    def __init__(self):
        self.lock, self.saying, self.lines = threading.RLock(), threading.Lock(), collections.deque()
        self.files, self.slots = Gate(1, self.refresh), Gate(1, self.refresh)
        self.folder = self.held = self.say = self.wish = self.picked = self.thread = self.key = None
        self.warning, self.trouble, self.written, self.last = None, None, 0.0, None
        self.ended = threading.Event()

    def begin(self, folder, system, jobs, default, stages, timeouts=False):
        """`jobs`: --jobs or None; `stages`: the keys of CEILINGS the run goes through; `timeouts`: --only-timeouts."""
        self.folder, self.system, self.jobs, self.default, self.stages, self.timeouts = folder, system, jobs, default, stages, timeouts
        self.id, self.started, self.pid = '%s-%d-%s' % (now(), os.getpid(), secrets.token_hex(4)), now(), os.getpid()
        os.makedirs(folder, exist_ok=True)
        self.held = open(os.path.join(folder, LOCK), 'a')
        try: fcntl.flock(self.held, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError: self.held.close(); self.held = None      # another run reports here: this one keeps its number

    def number(self, key):
        return number(self.jobs, self.default, CEILINGS[key], self.wish and self.wish['jobs'], self.timeouts)

    def threads(self):
        """As many threads as any stage can ever use."""
        return max(max(self.number(k) + number(self.jobs, self.default, CEILINGS[k], None)) for k in self.stages)

    def pool(self): return Pool(self.threads(), (self.files, self.slots))

    def stage(self, key):
        """Starts a stage; how many files it begins with. The log's lines wait for speak()."""
        with self.lock:
            self.say, self.key = None, key
            self.n, self.most = self.number(key)
            self.since = self.at = time.monotonic(); self.spent = 0.0
            for g in (self.files, self.slots): g.set_limit(self.n)
            why = self.why()
            if not self.held: why = '; '.join(w for w in (why, 'fixed: another run reports in this folder') if w)
            if why: self.lines.append('# jobs: %d at a time since %s (%s)' % (self.n, now(), why))
            self._write()
            if self.held and not self.thread:
                self.thread = threading.Thread(target=self._watch, daemon=True); self.thread.start()
            return self.n

    def why(self):
        """Why the number is another than the one asked for ('' when it is that one)."""
        what = NOUNS[self.key]
        if self.wish:
            asked = 'chosen %d' % self.wish['jobs']
            if self.n == self.wish['jobs']: return asked
            return asked + (', at most %d: the --jobs of this pass' % self.most if self.most < CEILINGS[self.key] else ', at most %d for %s' % (self.most, what))
        if self.jobs: return '--jobs %d as given, above the %d advised for %s' % (self.jobs, CEILINGS[self.key], what) if self.n > CEILINGS[self.key] else ''
        return 'no --jobs given, at most %d for %s' % (self.most, what) if self.n < self.default else ''

    def speak(self, say):
        """The log of this stage from here on (`say`: a line into it), its header written."""
        self.say = say; self._flush()

    def _flush(self):
        with self.saying:
            while self.say and self.lines: self.say(self.lines[0]); self.lines.popleft()      # a closed log: kept for the next stage's

    def refresh(self):
        """Looks at the wish and takes a new one up. Never raises: the run goes on as it was."""
        if not self.held or not self.key: return
        try:
            with self.lock: self._look()
            self._flush()
        except Exception: pass      # noqa: the number never costs the run

    def _look(self):
        if self.ended.is_set(): return
        warning = None
        try:
            got = read_wish(self.folder)
            if got is None: warning = self.wish and '%s is missing' % WISH
            elif got['run'] != self.id: warning = self.wish and '%s is of another run' % WISH; got = None
        except ValueError as e: got, warning = None, '%s %s' % (WISH, e)
        if warning: warning += ': %d at a time stays' % self.n
        new = warning != self.warning
        self.warning = warning
        if new and warning: self.lines.append('# jobs warning: ' + warning)
        if got and (not self.wish or got['id'] != self.wish['id']):
            before = self.wish and self.wish['jobs'], self.n
            self.wish, self.picked, new = got, now(), True
            self._count()
            self.n, self.most = self.number(self.key)
            for g in (self.files, self.slots): g.set_limit(self.n)
            if before != (got['jobs'], self.n): self.lines.append('# jobs: %d at a time since %s (%s)' % (self.n, self.picked, self.why()))
        if new: self._write()

    def _count(self):
        t = time.monotonic(); self.spent += self.n * (t - self.at); self.at = t

    def mean(self):
        """How many files at a time the stage was allowed, on average so far."""
        with self.lock:
            self._count()
            return round(self.spent / (self.at - self.since), 2) if self.at - self.since > 1 else self.n

    def running(self):
        return self.slots.running if self.key in ('assemblies', 'opened', 'opened, plugin') else self.files.running

    def _write(self, ended=False):
        if not self.held: return
        state = {'run': self.id, 'pid': self.pid, 'born': born(self.pid), 'system': self.system, 'started': self.started, 'stage': self.key, 'noun': NOUNS[self.key],
                 'wanted': self.wish and self.wish['jobs'], 'wish': self.wish and self.wish['id'], 'picked_up': self.picked, 'jobs': self.jobs, 'ceiling': self.most,
                 'effective': self.n, 'running': self.running(), 'paused': self.n == 0, 'why': self.why(), 'warning': self.warning,
                 'numbers': {k: self.number(k)[0] for k in self.stages}, 'ended': ended}
        if state == self.last and time.time() - self.written < BEAT: return
        try: write_json(os.path.join(self.folder, STATE), dict(state, updated=time.time()))
        except OSError as e:
            if not self.trouble: self.trouble = True; self.lines.append('# jobs warning: the run cannot write %s (%s)' % (STATE, e.strerror or e))
            return
        self.last, self.written, self.trouble = state, time.time(), None

    def _watch(self):
        while not self.ended.wait(EVERY):
            self.refresh()
            with contextlib.suppress(Exception), self.lock:
                if not self.ended.is_set(): self._write()

    def __enter__(self): return self

    def __exit__(self, *_):
        self.ended.set()
        for g in (self.files, self.slots): g.close()
        if self.thread: self.thread.join()
        if self.held:
            with self.lock:
                if self.key: self._write(ended=True)
            self.held.close()


# --- the side that asks and looks ------------------------------------------------------------

def folders(out):
    """The folders a run started without --out reports in, below `out`."""
    return [out, os.path.join(out, 'fusion')]


NONE = 'No run that takes a change is going.'


def view(folder):
    """What the run of `folder` reports, for the page and the terminal: `live`, `text` (in words),
    and when live also `run`, `system`, `noun`, `value` and `max` (the slider's), `wish`, `effective`,
    `running`, `warning`, `picked` (when the run took the wish up)."""
    off = lambda text: {'live': False, 'text': text}
    try: s = read_json(os.path.join(folder, STATE))
    except FileNotFoundError: return off(NONE)
    except (OSError, ValueError) as e: return off('What the last run reported cannot be read (%s).' % e)
    try:
        if s['ended'] is True: return off('No run is going; the last one ended %s.' % datetime.datetime.fromtimestamp(s['updated']).strftime('%d %b %H:%M:%S'))
        if not alive(s['pid'], s['born']): return off('No run is going: the process of the last one is gone (last sign %s).' % datetime.datetime.fromtimestamp(s['updated']).strftime('%d %b %H:%M:%S'))
        if time.time() - s['updated'] > STALE: return off('The run does not answer (last sign %s).' % datetime.datetime.fromtimestamp(s['updated']).strftime('%H:%M:%S'))
        n, running, wanted = s['effective'], s['running'], s['wanted']
        said = 'You chose %d' % wanted if wanted is not None else 'Started with %d' % n
        if wanted is not None and n != wanted: said += ', this stage takes at most %d' % s['ceiling']
        if running > n: said += ': %d still running, %s' % (running, 'then it pauses' if n == 0 else 'going down to %d' % n)
        elif n == 0: said += ': paused, nothing new starts'
        else: said += ': %d running' % running
        said += '.'
        if wanted is None and s['why']: said += ' (%s)' % s['why']
        if s['warning']: said += ' Warning: %s.' % s['warning']
        return {'live': True, 'text': said, 'picked': s['picked_up'][11:19] if wanted is not None else None, 'run': str(s['run']), 'system': str(s['system']), 'noun': str(s['noun']), 'max': int(s['ceiling']), 'value': min(n, s['ceiling']),
                'wish': s['wish'], 'effective': int(n), 'running': int(running), 'warning': s['warning'], 'numbers': dict(s['numbers'])}
    except (KeyError, TypeError, ValueError, OverflowError, OSError): return off('What the last run reported cannot be read.')


def going(folder):
    """Whether the run of `folder` goes: True, False when it ended or its process is gone (a run
    that was stopped never says it ended), None when the folder holds no word of a run."""
    try:
        s = read_json(os.path.join(folder, STATE))
        return s['ended'] is not True and bool(alive(s['pid'], s['born']))
    except (OSError, ValueError, KeyError, TypeError): return None


def ask(folder, run, jobs):
    """Asks the run `run` of `folder` for `jobs` files at a time; the wish's id. ValueError when
    the number is none or that run is not going."""
    if not valid(jobs): raise ValueError('a whole number from 0 to %d' % MOST)
    v = view(folder)
    if not v['live'] or v['run'] != run: raise LookupError(v['text'] if not v['live'] else 'another run is going now')
    wish = secrets.token_hex(8)
    write_json(os.path.join(folder, WISH), {'run': run, 'jobs': jobs, 'id': wish, 'at': now()}, sync=True)
    return wish


def command(argv, out):
    """`tools/corpus.py jobs [N] [--system S] [--out DIR]`: an exit status."""
    argv, opt = list(argv), {'--system': None, '--out': None}
    for flag in opt:
        if flag in argv:
            i = argv.index(flag)
            if i + 1 >= len(argv): return 'usage: corpus.py jobs [N] [--system inventor|fusion] [--out DIR]'
            opt[flag] = argv[i + 1]; del argv[i:i + 2]
    if len(argv) > 1 or argv and not (argv[0].isascii() and argv[0].isdigit() and valid(int(argv[0]))): return 'usage: corpus.py jobs [N], N a whole number from 0 (pause) to %d' % MOST
    seen = [(f, view(f)) for f in folders(os.path.abspath(opt['--out'] or out))]
    going = [(f, v) for f, v in seen if v['live'] and opt['--system'] in (None, v['system'].lower())]
    if not argv:
        for _, v in going: print('%s, %s at a time (0 to %d): %s' % (v['system'], v['noun'], v['max'], v['text']))
        if not going: print(next((v['text'] for _, v in seen if v['text'] != NONE), NONE))
        return 0
    if not going: return 'no run is going: nothing is changed'
    if len(going) > 1: return 'two runs are going: name one with --system inventor or --system fusion'
    folder, v = going[0]
    try: wish = ask(folder, v['run'], int(argv[0]))
    except (LookupError, OSError) as e: return 'nothing is changed: %s' % e
    for _ in range(100):
        v = view(folder)
        if not v['live'] or v['wish'] == wish: break
        time.sleep(0.1)
    taken = v['live'] and v['wish'] == wish
    print(v['text'] + (' Picked up by the run at %s.' % v['picked'] if taken else ''))
    return 0 if taken else 'the run has not picked it up'
