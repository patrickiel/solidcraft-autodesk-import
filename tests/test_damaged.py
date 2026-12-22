"""Damaged files: the importer must end with a result or a refusal, whatever the file holds.
It may not crash, run on without end or take memory without bound: the plugin opens files
from anywhere.

Each fixture part is damaged many times, the same way every time (a fixed seed), and read by
the built `autodesk2sc` without SolidCraft. Two kinds of copy:

- damage in the file's bytes: the container and the packed streams. A packed stream that is
  damaged no longer unpacks (its checksum), so this reaches the container's reader only;
- damage inside a stream: the stream is unpacked, damaged and packed again into its place, so
  that the readers of the nodes, the history and the stored solid get it.

One Fusion design is damaged the same way when the corpus is there (none is committed): a
member of the archive is damaged and the archive written again.

A part with damage inside its history's streams only is never refused: its stored solid is
whole, so it is that solid (docs/inventor/MAPPING.md "A history that cannot be read").

A copy that fails is kept in out/damaged/ under the name the failure gives.
DAMAGED_COPIES=N makes N copies of each file with damage inside a stream (default 24) and a
third as many with damage in the file's bytes: a larger N is a search, the test is the first
24 of it. Needs the built `autodesk2sc`; the memory limit needs `prlimit` (Linux)."""
import glob, io, json, os, random, shutil, struct, subprocess, sys, tempfile, unittest, zipfile, zlib
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FIX = os.path.join(ROOT, 'tests', 'fixtures')
KEPT = os.path.join(ROOT, 'out', 'damaged')
# one body in a component placed once (as tests/test_fusion_plugin.py)
FUSION = (glob.glob(os.path.join(ROOT, 'corpus', 'fusion', 'files', '**', 'Lego.f3d'), recursive=True) + [None])[0]
COPIES = int(os.environ.get('DAMAGED_COPIES') or 24)
SECONDS = 60          # the largest fixture is read in under a second
MEMORY = 2 << 30      # and in 25 MiB
PRLIMIT = shutil.which('prlimit')
# what is asked of each copy: a part's history as a design document and its stored solid;
# a Fusion design's history and the design of its exact solids
PART = (['--json', '--emit', 'document', '{}'], ['--json', '--emit', 'step', '{}'])
DESIGN = (['{}', '--history-blockers'], ['{}', '--no-run', '-o', '{out}'])
SOLID, HISTORY = 'PmBRepSegment', 'PmDCSegment'
REFUSAL = (0, 1, 3)   # a result; the file cannot be read; its stored solid cannot be carried over
END = 0xFFFFFFFA      # a sector number from here on ends a chain


def streams(data):
    """The streams of the compound file `data`: (name, the pieces of the file that hold its
    bytes in order, as (offset, length))."""
    if data[:8] != bytes.fromhex('d0cf11e0a1b11ae1'):
        raise ValueError('no compound file')
    size = 1 << struct.unpack_from('<H', data, 30)[0]
    _, first_dir, _, cutoff, first_minifat, _, difat, _ = struct.unpack_from('<8I', data, 44)
    words = lambda sector: struct.unpack_from('<%dI' % (size // 4), data, (sector + 1) * size)
    fat_sectors = [s for s in struct.unpack_from('<109I', data, 76) if s < END]
    while difat < END:
        more = words(difat)
        fat_sectors += [s for s in more[:-1] if s < END]
        difat = more[-1]
    fat = [w for s in fat_sectors for w in words(s)]

    def chain(start, table):
        out = []
        while start < END:
            out.append(start)
            start = table[start]
            if len(out) > len(table):
                raise ValueError('a chain without end')
        return out

    directory = b''.join(data[(s + 1) * size:(s + 2) * size] for s in chain(first_dir, fat))
    entries = [directory[i:i + 128] for i in range(0, len(directory), 128)]
    minifat = [w for s in chain(first_minifat, fat) for w in words(s)]
    root = chain(struct.unpack_from('<I', entries[0], 116)[0], fat)   # holds the small streams
    out = []
    for e in entries:
        if e[66] != 2:
            continue
        name = e[:max(struct.unpack_from('<H', e, 64)[0] - 2, 0)].decode('utf-16-le', 'replace')
        start, length = struct.unpack_from('<IQ', e, 116)
        if size == 512:
            length &= 0xFFFFFFFF
        if length < cutoff:
            pieces = [((root[k * 64 // size] + 1) * size + k * 64 % size, 64) for k in chain(start, minifat)]
        else:
            pieces = [((s + 1) * size, size) for s in chain(start, fat)]
        kept = []
        for offset, n in pieces:
            n = min(n, length - sum(m for _, m in kept))
            if n > 0:
                kept.append((offset, n))
        out.append((name, kept))
    return out


def packed_block(stream):
    """Where the packed block of a segment's stream starts and what it unpacks to, or None:
    the block is the rest of the stream after a short head (docs/inventor/FORMAT.md
    section 2)."""
    for at in range(min(len(stream) - 2, 400)):
        if stream[at] == 0x78 and stream[at + 1] in (0x01, 0x5E, 0x9C, 0xDA):
            unpack = zlib.decompressobj()
            try:
                data = unpack.decompress(stream[at:])
            except zlib.error:
                continue
            if unpack.eof and data:
                return at, data
    return None


def segment_name(meta):
    """The segment an M stream names (text8, u16, 16 bytes, text16), or ''."""
    try:
        at = 4 + struct.unpack_from('<I', meta, 0)[0] + 18
        return meta[at + 4:at + 4 + 2 * struct.unpack_from('<I', meta, at)[0]].decode('utf-16-le')
    except (struct.error, UnicodeDecodeError):
        return ''


def damaged(rng, data):
    """`data` with one damage, and what the damage is."""
    data, n = bytearray(data), len(data)
    kind = rng.choice(('bytes', 'bytes', 'number', 'number', 'number', 'zeros', 'moved', 'cut'))
    at = rng.randrange(n)
    what = '%s at %d of %d' % (kind, at, n)
    if kind == 'bytes':            # a few bytes anywhere
        for _ in range(rng.choice((1, 1, 4, 16))):
            data[rng.randrange(n)] = rng.randrange(256)
        what = kind
    elif kind == 'number':         # a count or a length that is far too large, or none
        value = struct.pack('<I', rng.choice((0xFFFFFFFF, 0x7FFFFFFF, 0x80000000, 0x00FFFFFF, 0x10000, 0)))
        data[at:at + 4] = value[:n - at]
    elif kind == 'zeros':          # a wiped run
        length = min(rng.choice((16, 256, 4096)), n - at)
        data[at:at + length] = bytes(length)
    elif kind == 'moved':          # a run from elsewhere in the file
        length = min(rng.choice((16, 256)), n - at)
        source = rng.randrange(n - length + 1)
        data[at:at + length] = data[source:source + length]
    else:                          # the end is missing
        del data[at:]
    return bytes(data), what


class Part:
    """A fixture part and its segments' streams, unpacked."""
    def __init__(self, path):
        self.path, self.name, self.modes = path, os.path.basename(path), PART
        with open(path, 'rb') as f:
            self.data = f.read()
        found = streams(self.data)
        content = {i: b''.join(self.data[o:o + n] for o, n in pieces) for i, (_, pieces) in enumerate(found)}
        names = {name[1:]: segment_name(content[i]) for i, (name, _) in enumerate(found) if name.startswith('M')}
        self.blocks = []           # (what it is, the stream's pieces, where its block starts, unpacked)
        for i, (name, pieces) in enumerate(found):
            block = packed_block(content[i])
            if block:
                label = '%s of %s' % (name[:1], names.get(name[1:]) or name)
                self.blocks.append((label, pieces, block[0], block[1]))

    def repacked(self, block, unpacked):
        """The file with `unpacked` in the place of the stream `block`, or None when it does
        not fit there once packed."""
        _, pieces, start, _ = block
        room = sum(n for _, n in pieces) - start
        packed = zlib.compress(unpacked, 9)
        if len(packed) > room:
            return None
        packed += bytes(room - len(packed))
        out, done, skip = bytearray(self.data), 0, start
        for offset, n in pieces:
            if skip >= n:
                skip -= n
                continue
            out[offset + skip:offset + n] = packed[done:done + n - skip]
            done, skip = done + n - skip, 0
        return bytes(out)

    def inside(self, rng, index):
        """A copy with damage inside a stream: the stored solid's, the history's and any
        other in turn."""
        wanted = ('B of ' + SOLID, 'B of ' + HISTORY, None)[index % 3]
        choice = [b for b in self.blocks if b[0] == wanted] or self.blocks
        block = rng.choice(choice)
        unpacked, what = damaged(rng, block[3])
        copy = self.repacked(block, unpacked)
        return copy, '%s, %s' % (block[0], what), block[0].endswith(' of ' + HISTORY)


class Design:
    """A Fusion design: an archive of members."""
    def __init__(self, path):
        self.path, self.name, self.modes = path, os.path.basename(path), DESIGN
        with open(path, 'rb') as f:
            self.data = f.read()
        with zipfile.ZipFile(io.BytesIO(self.data)) as z:
            self.members = [(info, z.read(info)) for info in z.infolist()]
        self.blocks = [i for i, (info, content) in enumerate(self.members) if content]

    def repacked(self, index, content):
        out = io.BytesIO()
        with zipfile.ZipFile(out, 'w') as z:
            for i, (info, old) in enumerate(self.members):
                z.writestr(info, content if i == index else old, compress_type=info.compress_type)
        return out.getvalue()

    def inside(self, rng, index):
        at = rng.choice(self.blocks)
        content, what = damaged(rng, self.members[at][1])
        return self.repacked(at, content), '%s, %s' % (self.members[at][0].filename.rsplit('/', 1)[-1], what), False


def ended(tool, args, codes=REFUSAL):
    """None when the importer ended with a result or a refusal (one of the exit `codes`),
    else what happened."""
    limit = [PRLIMIT, '--as=%d' % MEMORY, '--'] if PRLIMIT else []
    try:
        run = subprocess.run(limit + [tool] + args, capture_output=True, timeout=SECONDS)
    except subprocess.TimeoutExpired:
        return 'no end after %d s' % SECONDS
    said = run.stderr.decode('utf-8', 'replace').strip()
    if run.returncode in codes and 'panicked' not in said:
        return None
    lines = said.splitlines()
    at = next((i for i, l in enumerate(lines) if 'panicked' in l or 'memory allocation' in l or 'overflowed' in l),
              max(len(lines) - 1, 0))
    line = ' '.join(lines[at:at + 2])      # a panic's message is on the line after it
    return ('ended by signal %d' % -run.returncode if run.returncode < 0 else 'exit code %d' % run.returncode) + ': ' + line[:300]


def copies(source):
    """The damaged copies of `source`, each as (label, a function giving its bytes or None)."""
    def inside(i):
        return lambda: source.inside(random.Random('%s inside %d' % (source.name, i)), i)

    def whole(i):
        return lambda: damaged(random.Random('%s whole %d' % (source.name, i)), source.data) + (False,)
    return [('inside %d' % i, inside(i)) for i in range(COPIES)] + [('whole %d' % i, whole(i)) for i in range(COPIES // 3)]


def check(tool, source, label, make, folder):
    """What went wrong with one damaged copy: a list of failures, and whether a copy was made."""
    data, what, history_alone = make()
    if data is None:
        return [], False
    stem, ext = os.path.splitext(source.name)
    name = '%s (%s)%s' % (stem, label, ext)
    work = tempfile.mkdtemp(dir=folder)
    path = os.path.join(work, name)
    with open(path, 'wb') as f:
        f.write(data)
    failures = []
    for mode in source.modes:
        # damage in the history alone: a result, never a refusal
        problem = ended(tool, [a.format(path, out=work) if a in ('{}', '{out}') else a for a in mode],
                        (0,) if history_alone else REFUSAL)
        if problem:
            os.makedirs(KEPT, exist_ok=True)
            shutil.copy(path, os.path.join(KEPT, name))
            failures.append('out/damaged/%s (%s) with %s: %s' % (name, what, ' '.join(a for a in mode if '{' not in a), problem))
    shutil.rmtree(work, ignore_errors=True)
    return failures, True


class Damaged(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tool = autodesk2sc.tool()
        cls.parts = [Part(p) for p in sorted(glob.glob(os.path.join(FIX, '**', '*.ipt'), recursive=True))]

    def read(self, sources):
        with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(4) as pool:
            jobs = [pool.submit(check, self.tool, s, label, make, folder) for s in sources for label, make in copies(s)]
            results = [j.result() for j in jobs]
        failures = [f for found, _ in results for f in found]
        made = sum(1 for _, was_made in results if was_made)
        # most copies are made: one whose stream does not fit its place once packed is not
        self.assertGreater(made, len(results) * 3 // 4)
        self.assertEqual(failures, [], '\n%d of %d damaged copies:\n%s' % (len(failures), made, '\n'.join(failures)))

    def test_a_damaged_part_ends_with_a_result_or_a_refusal(self):
        self.assertEqual(len(self.parts), 15)
        for part in self.parts:
            self.assertTrue(any(b[0] == 'B of ' + SOLID for b in part.blocks), part.name)
        self.read(self.parts)

    @unittest.skipUnless(FUSION, 'needs corpus/fusion/files')
    def test_a_damaged_fusion_design_ends_with_a_result_or_a_refusal(self):
        self.read([Design(FUSION)])

    def test_a_stream_packed_again_unchanged_reads_as_before(self):
        # the way damage gets inside a stream is sound: without damage the importer gives the same
        part = self.parts[0]
        with tempfile.TemporaryDirectory() as folder:
            copy = part.data
            for block in part.blocks:
                again = Part.__new__(Part)
                again.data = copy
                copy = again.repacked(block, block[3]) or copy
            self.assertNotEqual(copy, part.data)
            given = []
            for data in (part.data, copy):
                path = os.path.join(folder, part.name)
                with open(path, 'wb') as f:
                    f.write(data)
                run = subprocess.run([self.tool, '--json', '--emit', 'document', path], capture_output=True)
                self.assertEqual(run.returncode, 0, run.stderr)
                given.append(run.stdout)
            self.assertEqual(given[0], given[1])

    def test_a_part_whose_history_cannot_be_read_is_its_stored_solid(self):
        # half of the history's stream is gone: the part is read all the same, its first loss
        # says that nothing of the history is, and its stored solid is the whole file's
        part = next(p for p in self.parts if p.name == 'verbinder.ipt')
        block = next(b for b in part.blocks if b[0] == 'B of ' + HISTORY)
        copy = part.repacked(block, block[3][:len(block[3]) // 2])
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, part.name)
            with open(path, 'wb') as f:
                f.write(copy)
            run = subprocess.run([self.tool, '--json', path], capture_output=True, text=True, timeout=SECONDS)
            self.assertEqual(run.returncode, 0, run.stderr)
            report = json.loads(run.stdout)
            self.assertEqual(report['loss'][0]['code'], 'features-unreadable', report['loss'][:1])
            self.assertEqual(report['loss'][0]['severity'], 'dropped')
            self.assertEqual(sum(report['features'].values()), 0, report['features'])
            made = [c['command'] for c in report['commands'] if c['command'].startswith(('sketch.', 'solid.', 'parameters.'))]
            self.assertEqual(made, [])
            solids = [subprocess.run([self.tool, '--json', '--emit', 'step', p], capture_output=True, timeout=SECONDS)
                      for p in (part.path, path)]
            self.assertEqual(solids[0].returncode, 0, solids[0].stderr)
            self.assertEqual(solids[0].stdout, solids[1].stdout)

    def test_a_reader_that_crashes_is_found(self):
        # the test itself: stand-ins for the importer that panic, are ended by a signal, do
        # not end and take memory without end
        with tempfile.TemporaryDirectory() as folder:
            def stand_in(name, body):
                path = os.path.join(folder, name)
                with open(path, 'w') as f:
                    f.write('#!/bin/sh\n' + body + '\n')
                os.chmod(path, 0o755)
                return path
            self.assertIsNone(ended(stand_in('fine', 'exit 0'), []))
            self.assertIsNone(ended(stand_in('refuses', 'echo "x: cannot be read" >&2; exit 1'), []))
            self.assertIn('exit code 101', ended(stand_in('panics', 'echo "thread main panicked at x.rs:1:" >&2; exit 101'), []))
            self.assertIn('signal 11', ended(stand_in('signal', 'kill -SEGV $$'), []))
            global SECONDS
            before, SECONDS = SECONDS, 1
            try:
                self.assertIn('no end', ended(stand_in('hangs', 'exec sleep 30'), []))
            finally:
                SECONDS = before
            if PRLIMIT:
                # as a Rust program: it is ended when it gets no memory
                takes = stand_in('takes', 'exec %s -c "\nimport os\ntry: bytearray(3 << 30)\nexcept MemoryError: os.abort()"'
                                 % sys.executable)
                self.assertIn('signal 6', ended(takes, []))


if __name__ == '__main__':
    unittest.main()
