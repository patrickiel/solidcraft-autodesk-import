"""The verdicts tools/check.py reads from the report `autodesk2sc` writes (no SolidCraft needed), its
time limit, the kept answers of solidcraft-cli (`Cache` needs the built `autodesk2sc` and
solidcraft-cli) and what the plugin would give beside each verdict (`Routes`; `Fixtures` needs
the built `autodesk2sc` and solidcraft-cli)."""
import contextlib, glob, io, json, os, shutil, stat, subprocess, sys, tempfile, time, unittest, unittest.mock
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools')); sys.path.insert(0, ROOT)
import check


def report(verdict, differences=()):
    return {'rebuild': {'ok': True}, 'reference': {'kind': 'stored solid', 'verdict': verdict, 'differences': list(differences), 'tolerance_mm': 0.01}}


class Verdicts(unittest.TestCase):
    def test_order(self):
        self.assertEqual(check.VERDICTS[:4], ['EXACT', 'WITHIN TOLERANCE', 'IMPORT ONLY', 'DIFFERS'])

    def test_reading(self):
        self.assertEqual(check.verdict(report('exact')), ('EXACT', []))
        self.assertEqual(check.verdict(report('within tolerance', ['volume +0.0400%'])), ('WITHIN TOLERANCE', ['volume +0.0400%']))
        self.assertEqual(check.verdict(report('differs', ['area +1.0000%'])), ('DIFFERS', ['area +1.0000%']))
        self.assertEqual(check.verdict({'rebuild': {'ok': False, 'message': 'x'}, 'reference': {}})[0], 'REBUILD FAILED')

    def test_no_solid(self):
        """A file with no solid body: no reference to compare with, and a verdict of its own."""
        none = {'rebuild': {'ok': True}, 'reference': {'kind': 'no solid', 'verdict': 'no solid', 'differences': [], 'blocked': ['no solid body']}}
        self.assertEqual(check.verdict(none), ('NO SOLID', ['the file holds no solid body and the history builds none']))
        built = {'rebuild': {'ok': True}, 'reference': {'kind': 'no solid', 'verdict': 'differs', 'blocked': ['no solid body'],
                                                        'differences': ['the history builds 1 solid body (1.0000 mm³) where the file holds no solid body']}}
        self.assertEqual(check.verdict(built)[0], 'DIFFERS')
        self.assertEqual(check.verdict({'rebuild': {'ok': True}, 'reference': {'kind': 'bbox only', 'blocked': ['no solid body']}})[0], 'NO REFERENCE')
        self.assertNotIn('NO SOLID', check.DONE)
        rows = [row('s.ipt', 'NO SOLID', 'history unchecked'), row('n.ipt', 'NO REFERENCE', 'history unchecked')]
        self.assertEqual(check.routes(rows)[1:], ([], [], []))      # the plugin gives the history unchecked: they agree
        lines = check.markdown(rows, *check.blockers(rows))
        self.assertIn('1 NO REFERENCE, 1 NO SOLID', lines[2])
        self.assertIn('| NO SOLID |', '\n'.join(lines))
        self.assertIn('data-kind="NO SOLID"', check.page(rows, *check.blockers(rows)))

    def test_import_only_is_not_exact(self):
        """A part whose body is brought in whole equals its stored solid without any history."""
        whole = report('exact'); whole['reference']['import_only'] = True
        self.assertEqual(check.verdict(whole)[0], 'IMPORT ONLY')
        near = report('within tolerance'); near['reference']['import_only'] = True
        self.assertEqual(check.verdict(near)[0], 'IMPORT ONLY')
        # a later feature that was lost shows as a difference, whatever was imported
        off = report('differs', ['volume +1.0000%']); off['reference']['import_only'] = True
        self.assertEqual(check.verdict(off)[0], 'DIFFERS')
        built = report('exact'); built['reference']['import_only'] = False
        self.assertEqual(check.verdict(built)[0], 'EXACT')
        rows = [{'result': 'IMPORT ONLY', 'loss_codes': {'body-import': 1}, 'blocked': []}]
        self.assertEqual(check.blockers(rows)[0]['body-import'], 0)

    def test_within_tolerance_is_not_exact(self):
        rows = [{'result': 'WITHIN TOLERANCE', 'loss_codes': {'projection': 1}, 'blocked': []}]
        codes, _ = check.blockers(rows)
        self.assertEqual(codes['projection'], 1)


class LostKinds(unittest.TestCase):
    """The lost features ranked by kind (`check.lost_kinds`), from the text of their losses."""
    @staticmethod
    def lost(kind, effect='it changed the solid: x', code='feature-kind'):
        return {'severity': 'dropped', 'subject': 'F1', 'code': code, 'message': 'feature F1 (old) is of a kind that is not carried over (%s); %s' % (kind, effect)}

    def test_ranking(self):
        coil, rib, idle = self.lost('coil'), self.lost('rib'), self.lost('trim', 'it did not change the solid: x')
        failed = {'severity': 'dropped', 'subject': 'Fillet1', 'code': 'feature-error', 'message': 'feature Fillet1 is not carried over: y; it changed the solid: x'}
        other = {'severity': 'dropped', 'subject': 'Sketch1', 'code': 'projection', 'message': 'z'}
        rows = [dict(row('p%d.ipt' % i, result), loss_items=items) for i, (result, items) in enumerate([
            ('DIFFERS', [coil, coil, idle, other]), ('DIFFERS', [coil, failed]), ('DIFFERS', [coil, rib]), ('EXACT', [rib]),
            ('NO REFERENCE', [self.lost('hem', 'whether it changed the solid is not known: x')]), ('DIFFERS', [idle, failed])])]
        self.assertEqual(check.lost_kinds(rows), [('coil', 3, 2, 1), ('hem', 1, 1, 1), ('rib', 1, 0, 0)])
        self.assertIn('| coil | 3 | 2 | 1 |', check.markdown(rows, *check.blockers(rows)))
        self.assertIn('<h3>Lost features by kind</h3>', check.page(rows, *check.blockers(rows)))
        self.assertNotIn('Lost features by kind', '\n'.join(check.markdown(rows[3:4], *check.blockers(rows[3:4]))))

    def test_the_importer_names_the_kind(self):
        part = os.path.join(ROOT, 'tests', 'fixtures', 'nist', 'INV_nist_ftc_06_asme1_2021.ipt')
        with tempfile.TemporaryDirectory() as out:
            subprocess.run([check.autodesk2sc.tool(), part, '--no-run', '-o', out], capture_output=True, check=True)
            told = json.load(open(glob.glob(os.path.join(out, '*.report.json'))[0], encoding='utf-8'))
        lost = [x['message'] for x in told['loss'] if x['code'] == 'feature-kind']
        self.assertIn(('boundary patch', True), [(check.KIND_LOST.search(m).group(1), check.NO_CHANGE in m) for m in lost])


class Lock(unittest.TestCase):
    def test_second_run_on_the_same_folder_stops(self):
        with tempfile.TemporaryDirectory() as top:
            holder = subprocess.Popen([sys.executable, '-c', 'import sys,time; sys.path.insert(0, %r); import check; '
                                       'f = check.take_lock(%r, "pid holder"); print("held", flush=True); time.sleep(30)' % (os.path.join(ROOT, 'tools'), top)],
                                      stdout=subprocess.PIPE, text=True)
            try:
                self.assertEqual(holder.stdout.readline().strip(), 'held')
                with self.assertRaises(SystemExit) as e: check.take_lock(top, 'pid second')
                self.assertIn('pid holder', str(e.exception.code))
            finally:
                holder.kill(); holder.wait()
            check.take_lock(top, 'pid third').close()      # a killed run leaves no stale lock


@unittest.skipIf(os.name == 'nt', 'the stub is a shell script')
class Timeout(unittest.TestCase):
    def test_slow_part_is_killed_with_its_children(self):
        with tempfile.TemporaryDirectory() as tmp:
            stub, pids = os.path.join(tmp, 'autodesk2sc'), os.path.join(tmp, 'pids')
            # stands in for autodesk2sc: starts a child that would outlive it, as solidcraft-cli would
            with open(stub, 'w') as f: f.write('#!/bin/sh\nsleep 60 &\necho $$ $! > %s\nwait\n' % pids)
            os.chmod(stub, stat.S_IRWXU)
            part = os.path.join(tmp, 'slow.ipt'); open(part, 'wb').close()
            old = os.environ.get('AUTODESK2SC'); os.environ['AUTODESK2SC'] = stub
            try:
                start = time.time()
                row = check.check_one(0, part, [tmp], os.path.join(tmp, 'out'), False, timeout=1)
            finally:
                if old is None: del os.environ['AUTODESK2SC']
                else: os.environ['AUTODESK2SC'] = old
            self.assertLess(time.time() - start, 10)
            self.assertEqual(row['result'], 'TIMEOUT')
            self.assertIn('TIMEOUT', check.VERDICTS)
            with open(pids) as f: started = [int(p) for p in f.read().split()]
            for pid in started:
                state = subprocess.run(['ps', '-o', 'stat=', '-p', str(pid)], capture_output=True, text=True).stdout.strip()
                self.assertTrue(state in ('', 'Z') or state.startswith('Z'), 'process %d still runs (%s)' % (pid, state))
            lines = check.markdown([row], *check.blockers([row]))
            self.assertIn('1 TIMEOUT', lines[2])
            self.assertIn('data-kind="TIMEOUT"', check.page([row], *check.blockers([row])))


def stub(tmp, script):
    """A shell script that stands in for `autodesk2sc` ($3 is the part's output folder)."""
    path = os.path.join(tmp, 'autodesk2sc')
    with open(path, 'w') as f: f.write('#!/bin/sh\n' + script)
    os.chmod(path, stat.S_IRWXU)
    return path


def check_with(tool, part, out, **more):
    old = os.environ.get('AUTODESK2SC'); os.environ['AUTODESK2SC'] = tool
    try: return check.check_one(0, part, [os.path.dirname(part)], out, False, **more)
    finally:
        if old is None: del os.environ['AUTODESK2SC']
        else: os.environ['AUTODESK2SC'] = old


@unittest.skipIf(os.name == 'nt', 'the stub is a shell script')
class Stuck(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        self.cache = os.path.join(self.tmp.name, 'cache'); os.makedirs(self.cache)
        self.part = os.path.join(self.tmp.name, 'slow.ipt'); open(self.part, 'wb').close()

    def killed(self, script, timeout=1, **more):
        return check_with(stub(self.tmp.name, script), self.part, os.path.join(self.tmp.name, 'out'), timeout=timeout, cache=self.cache, **more)

    def inputs(self):
        return [m for m in os.listdir(self.cache) if not m.startswith('file-')]

    def test_input_that_took_the_whole_limit_is_marked(self):
        row = self.killed('mkdir -p "$3"; echo abc123 > "$3/running"; sleep 60\n')
        self.assertEqual(row['result'], 'TIMEOUT')
        self.assertEqual(self.inputs(), ['abc123.timeout'])      # the part itself is kept too (Again)

    def test_input_that_only_came_last_is_not_marked(self):
        # most of the limit went into earlier inputs: this one may well finish next time
        row = self.killed('mkdir -p "$3"; sleep 1.5; echo abc123 > "$3/running"; sleep 60\n', timeout=2)
        self.assertEqual(row['result'], 'TIMEOUT')
        self.assertEqual(self.inputs(), [])

    def test_marked_input_is_a_timeout_at_once(self):
        row = self.killed('echo "no result after 300 s in an earlier run on the same input (not tried again)" >&2; exit 4\n', timeout=30)
        self.assertEqual(row['result'], 'TIMEOUT')
        self.assertIn('not tried again', row['differences'][0])

    def test_marks_go_when_the_limit_grows_or_on_retry(self):
        mark = os.path.join(self.cache, 'abc123.timeout')
        def left(limit, retry=False):
            with open(mark, 'w') as f: f.write('290')
            check.clear_marks(self.cache, limit, retry)
            return os.path.exists(mark)
        self.assertTrue(left(300))
        self.assertFalse(left(600))
        self.assertFalse(left(300, retry=True))
        self.assertEqual(os.listdir(self.cache), [])

    def test_a_retry_asks_every_input_again_and_the_kept_files_only_when_all_are_retried(self):
        """One run, no second attempt to count: --only-timeouts and --retry-timeouts forget every
        marked input. The mark of a file kept for a timeout is its file's matter: only
        --retry-timeouts, which starts every file, takes them all away."""
        asm = os.path.join(self.cache, 'assemblies'); os.makedirs(asm)
        def marks(**how):
            for folder, name in ((self.cache, 'abc123'), (self.cache, 'file-abc'), (asm, 'assembly-abc'), (asm, 'part-abc')): check.mark_input(folder, name, 290)
            check.clear_marks(self.cache, **how)
            return sorted(f for _d, _s, fs in os.walk(self.cache) for f in fs)
        self.assertEqual(len(marks(limit=300)), 4)                                               # a plain run
        self.assertEqual(marks(limit=600), ['assembly-abc.timeout', 'file-abc.timeout'])       # a longer limit: each kept file is looked at alone
        self.assertEqual(marks(limit=300, retry=True, only=True), ['assembly-abc.timeout', 'file-abc.timeout', 'part-abc.timeout'])
        self.assertEqual(marks(limit=300, retry=True), [])


def row(part, result, gives=None, **more):
    r = {'part': part, 'file': part, 'release': 2024, 'result': result, 'differences': [], 'blocked': [], 'features': {}, 'losses': 0, 'loss_items': [], 'loss_codes': {}}
    if gives: r['plugin'] = dict({'gives': gives, 'reason': 'differs' if gives == 'exact body' else 'exact'}, **more)
    return r


class Routes(unittest.TestCase):
    """The document route beside the script verdict: counted apart, never a verdict."""
    ROWS = [row('a.ipt', 'EXACT', 'history'), row('b.ipt', 'EXACT', 'exact body', failed_features=[{'name': 'Fillet1', 'error': 'x'}], differences=['volume -1.0000%']),
            row('c.ipt', 'DIFFERS', 'history'), row('d.ipt', 'DIFFERS', 'exact body'), row('e.ipt', 'IMPORT ONLY', 'import only'),
            row('f.ipt', 'NO REFERENCE', 'history unchecked'), row('g.ipt', 'TIMEOUT', 'not known'), row('h.ipt', 'WITHIN TOLERANCE', 'history'),
            row('i.ipt', 'REBUILD FAILED', 'exact body'), row('j.ipt', 'TIMEOUT', 'exact body'), row('k.ipt', 'EXACT', 'import only')]

    def test_disagreements(self):
        table, body, history, other = check.routes(self.ROWS)
        self.assertEqual((table[('EXACT', 'history')], table[('EXACT', 'exact body')], table[('DIFFERS', 'history')]), (1, 1, 1))
        self.assertEqual([r['part'] for r in body], ['b.ipt'])
        self.assertEqual([r['part'] for r in history], ['c.ipt'])
        self.assertEqual([r['part'] for r in other], ['k.ipt'])

    def test_reports(self):
        rows = self.ROWS
        self.assertEqual(check.plugin_line(rows), 'plugin would give: 3 history, 2 import only, 4 exact body, 1 history unchecked, 1 not known')
        lines = check.markdown(rows, *check.blockers(rows))
        self.assertIn('3 EXACT', lines[2])      # the verdicts are counted as before
        self.assertTrue(lines[4].startswith('plugin would give: 3 history'))
        text = '\n'.join(lines)
        self.assertIn('| EXACT | 1 | 1 | 1 |  |  |', text)
        self.assertIn('- `b.ipt`: EXACT, plugin exact body (differs, 1 feature failed in the document: volume -1.0000%)', text)
        self.assertIn('| Losses | Plugin gives |', text)
        page = check.page(rows, *check.blockers(rows))
        self.assertIn('Routes disagree', page); self.assertIn('plugin: exact body', page)

    def test_without_the_document_route_nothing_is_added(self):
        rows = [row('a.ipt', 'EXACT'), row('b.ipt', 'DIFFERS')]
        self.assertIsNone(check.plugin_line(rows))
        text = '\n'.join(check.markdown(rows, *check.blockers(rows)))
        self.assertNotIn('plugin', text.lower()); self.assertNotIn('Routes disagree', text)
        self.assertNotIn('Routes disagree', check.page(rows, *check.blockers(rows)))

    @unittest.skipIf(os.name == 'nt', 'the stub is a shell script')
    def test_document_route_that_times_out_leaves_the_verdict(self):
        report = {'release': {'year': 2024}, 'loss': [], 'rebuild': {'ok': True}, 'reference': {'kind': 'stored solid', 'verdict': 'exact', 'differences': []}}
        with tempfile.TemporaryDirectory() as tmp:
            part = os.path.join(tmp, 'slow.ipt'); open(part, 'wb').close()
            tool = stub(tmp, 'case "$2" in --as-plugin) sleep 60;; *) mkdir -p "$3"; echo \'%s\' > "$3/slow.report.json";; esac\n' % json.dumps(report))
            start = time.time()
            got = check_with(tool, part, os.path.join(tmp, 'out'), timeout=2, document=True)
            self.assertLess(time.time() - start, 10)
            self.assertEqual(got['result'], 'EXACT')
            self.assertEqual(got['plugin']['gives'], 'not known')
            self.assertIn('timeout', got['plugin']['reason'])
            self.assertNotIn('plugin', check_with(tool, part, os.path.join(tmp, 'out'), timeout=2))      # --no-document
            # the script route used the whole limit: the document route is not started
            slow = stub(tmp, 'sleep 60\n')
            got = check_with(slow, part, os.path.join(tmp, 'out'), timeout=1, document=True)
            self.assertEqual((got['result'], got['plugin']['gives']), ('TIMEOUT', 'not known'))


@unittest.skipIf(os.name == 'nt', 'the stub is a shell script')
class Again(unittest.TestCase):
    """One run, no timeout pass: a part's route that has no result within the limit once is not
    started by the runs after it (as an assembly's), until --only-timeouts or --retry-timeouts."""
    REPORT = {'release': {'year': 2024}, 'loss': [], 'rebuild': {'ok': True}, 'reference': {'kind': 'stored solid', 'verdict': 'exact', 'differences': []}}

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        t = self.tmp.name
        self.cache, self.calls = os.path.join(t, 'cache'), os.path.join(t, 'calls')
        os.makedirs(self.cache)
        self.part = os.path.join(t, 'slow.ipt'); open(self.part, 'wb').close()
        # `script` and `plugin` say which route never ends
        self.tools = {slow: stub(os.path.join(t, slow), 'echo "$2" >> %s\ncase "$2" in --as-plugin) %s\n mkdir -p "$4"; echo \'{"gives": "history", "reason": "exact"}\' > "$4/slow.plugin.json";;\n'
                                                        '*) %s\n mkdir -p "$3"; echo \'%s\' > "$3/slow.report.json";; esac\n'
                                 % (self.calls, 'sleep 60' if slow == 'plugin' else '', 'sleep 60' if slow == 'script' else '', json.dumps(self.REPORT)))
                      for slow in ('script', 'plugin', 'none') if not os.makedirs(os.path.join(t, slow))}

    def run_part(self, slow, retry=False, timeout=1):
        if os.path.exists(self.calls): os.remove(self.calls)
        start = time.time()
        row = check_with(self.tools[slow], self.part, os.path.join(self.tmp.name, 'out'), timeout=timeout, cache=self.cache, document=True, retry=retry)
        with open(self.calls) if os.path.exists(self.calls) else io.StringIO('') as f: return row, f.read().split(), time.time() - start

    def test_one_timeout_and_the_part_is_not_started_again(self):
        row, calls, _ = self.run_part('script')
        self.assertEqual((row['result'], calls), ('TIMEOUT', ['-o']))
        self.assertFalse(check.not_started(row))             # it ran, and ran out
        # the plugin's route had none of the part's limit left: no result either, kept too
        self.assertEqual(len(os.listdir(self.cache)), 2)
        self.assertTrue(all(m.startswith('file-') and m.endswith('.timeout') for m in os.listdir(self.cache)))
        row, calls, took = self.run_part('none', timeout=1)  # the next run, whatever the part would do now
        self.assertEqual((row['result'], calls), ('TIMEOUT', []))
        self.assertLess(took, 0.9)
        self.assertEqual(row['differences'], [check.check_assembly.KEPT])
        self.assertTrue(check.not_started(row))
        self.assertEqual(row['plugin']['gives'], 'not known'); self.assertIn('not started: ', row['plugin']['reason'])
        self.assertTrue(check.timed_out(row))                # --only-timeouts takes it

    def test_a_retry_starts_it_and_takes_it_off_the_list_when_it_finishes(self):
        self.run_part('script')
        row, calls, _ = self.run_part('script', retry=True)  # started again, no result again: it stays kept
        self.assertEqual((row['result'], calls), ('TIMEOUT', ['-o']))
        self.assertEqual(len(os.listdir(self.cache)), 2)
        row, calls, _ = self.run_part('none', retry=True)    # the part is fast now
        self.assertEqual((row['result'], calls, row['plugin']['gives']), ('EXACT', ['-o', '--as-plugin'], 'history'))
        self.assertEqual(os.listdir(self.cache), [])
        row, calls, _ = self.run_part('none')                # and the next run starts it
        self.assertEqual((row['result'], calls), ('EXACT', ['-o', '--as-plugin']))

    def test_a_longer_limit_starts_it(self):
        self.run_part('script')
        row, calls, _ = self.run_part('none', timeout=30)
        self.assertEqual((row['result'], calls), ('EXACT', ['-o', '--as-plugin']))

    def test_the_plugins_route_alone(self):
        row, calls, _ = self.run_part('plugin')
        self.assertEqual((row['result'], row['plugin']['gives'], len(os.listdir(self.cache))), ('EXACT', 'not known', 1))
        row, calls, took = self.run_part('plugin')
        self.assertEqual((row['result'], calls), ('EXACT', ['-o']))      # the script route runs as ever
        self.assertTrue(row['plugin']['reason'].startswith('timeout: not started: '), row['plugin'])
        self.assertFalse(check.not_started(row))
        self.assertLess(took, 0.9)

    def test_a_mark_is_for_the_file_as_it_was(self):
        self.run_part('script')
        with open(self.part, 'wb') as f: f.write(b'another part now')
        row, calls, _ = self.run_part('plugin', timeout=1)
        self.assertEqual((row['result'], calls), ('EXACT', ['-o', '--as-plugin']))

    def test_without_a_cache_nothing_is_marked(self):
        old = os.environ.get('AUTODESK2SC'); os.environ['AUTODESK2SC'] = self.tools['script']
        self.addCleanup(lambda: os.environ.pop('AUTODESK2SC') if old is None else os.environ.update(AUTODESK2SC=old))
        for _ in range(2):
            row = check.check_one(0, self.part, [self.tmp.name], os.path.join(self.tmp.name, 'out'), False, timeout=1, document=True)
            self.assertEqual(row['result'], 'TIMEOUT'); self.assertFalse(check.not_started(row))


class NewTimeouts(unittest.TestCase):
    """The list a run gives of its new timeouts: what had a result in the run before and is
    TIMEOUT now, by name with that result."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        self.base = os.path.join(self.tmp.name, 'check-report')

    def before(self, rows):
        with open(self.base + '.prev.json', 'w') as f: json.dump(rows, f)

    def test_by_name_with_the_result_before(self):
        self.before([row('a.ipt', 'EXACT', 'history'), row('b.ipt', 'TIMEOUT', 'not known'), row('c.ipt', 'DIFFERS', 'exact body'), row('d.ipt', 'EXACT', 'history')])
        now = [row('a.ipt', 'TIMEOUT', 'not known'), row('b.ipt', 'TIMEOUT', 'not known'), row('c.ipt', 'DIFFERS', 'exact body'), row('new.ipt', 'TIMEOUT', 'not known'),
               dict(row('d.ipt', 'EXACT', 'not known'), plugin={'gives': 'not known', 'reason': 'timeout: no result'})]
        found = check.new_timeouts(now, self.base)
        self.assertEqual(found, [{'file': 'a.ipt', 'before': 'EXACT'}, {'file': 'd.ipt', 'route': 'plugin', 'before': 'plugin gave history'}])
        self.assertEqual(check.new_lines(found, 'parts'), ['New timeouts (parts that had a result in the run before and are TIMEOUT now): 2',
                                                           '- `a.ipt`: was EXACT', '- `d.ipt` (plugin): was plugin gave history'])
        self.assertIn('- `a.ipt`: was EXACT', check.markdown(now, *check.blockers(now), new=check.new_lines(found, 'parts')))
        now[0]['differences'] = ["no result: SolidCraft's process was ended by signal 9"]      # no result, but not for the time limit
        found = check.new_timeouts(now, self.base)
        self.assertEqual(found[0], {'file': 'a.ipt', 'before': 'EXACT', 'ended': True})
        self.assertEqual(check.new_lines(found, 'parts')[1], '- `a.ipt`: was EXACT (a process ended by a signal)')

    def test_none_is_said(self):
        self.before([row('a.ipt', 'EXACT', 'history')])
        self.assertEqual(check.new_timeouts([row('a.ipt', 'EXACT', 'history')], self.base), [])
        self.assertEqual(check.new_lines([], 'parts'), ['New timeouts (parts that had a result in the run before and are TIMEOUT now): none'])

    def test_without_a_run_before_it_is_not_known(self):
        self.assertIsNone(check.new_timeouts([row('a.ipt', 'TIMEOUT')], self.base))
        self.assertIn('not known', check.new_lines(None, 'parts')[0])

    def test_an_assembly_by_either_route(self):
        asm = lambda name, result, plugin=None: dict({'assembly': name, 'file': '/x/' + name, 'result': result, 'differences': []}, **({'plugin': {'result': plugin, 'differences': []}} if plugin else {}))
        self.before([asm('a.iam', 'ASSEMBLY EXACT', 'ASSEMBLY EXACT'), asm('b.iam', 'ASSEMBLY DIFFERS', 'ASSEMBLY EXACT')])
        found = check.new_timeouts([asm('a.iam', 'ASSEMBLY EXACT', 'TIMEOUT'), asm('b.iam', 'TIMEOUT', 'TIMEOUT')], self.base, 'assembly')
        self.assertEqual(found, [{'file': 'a.iam', 'route': 'plugin', 'before': 'ASSEMBLY EXACT'}, {'file': 'b.iam', 'before': 'ASSEMBLY DIFFERS'}])


def killer(folder):
    """A `solidcraft-cli` in `folder` that says its version and ends itself by SIGKILL on every
    other call, as the kernel ends one at a memory cap; those calls are listed in `folder`/calls."""
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, 'solidcraft-cli')
    with open(path, 'w') as f: f.write('#!/bin/sh\n[ "$1" = --version ] && echo "solidcraft-cli 0.0.0" && exit 0\necho "$@" >> %s\nkill -9 $$\n' % os.path.join(folder, 'calls'))
    os.chmod(path, stat.S_IRWXU)
    return path


@unittest.skipIf(os.name == 'nt', 'the stub is a shell script')
class Ended(unittest.TestCase):
    """A process ended by a signal gave no answer: the part is TIMEOUT with words that say so,
    no answer is kept, and the part is not started again, as after a timeout."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        self.cache = os.path.join(self.tmp.name, 'cache'); os.makedirs(self.cache)
        self.part = os.path.join(self.tmp.name, 'big.ipt'); open(self.part, 'wb').close()

    def test_an_importer_ended_by_a_signal_is_no_result(self):
        tool = stub(self.tmp.name, 'case "$2" in --as-plugin) mkdir -p "$4"; echo \'{"gives": "history", "reason": "exact"}\' > "$4/big.plugin.json";; *) kill -9 $$;; esac\n')
        row = check_with(tool, self.part, os.path.join(self.tmp.name, 'out'), timeout=30, cache=self.cache, document=True)
        self.assertEqual(row['result'], 'TIMEOUT')
        self.assertEqual(row['differences'], ["no result: the importer's process was ended by signal 9 (out of memory at the run's cap?)"])
        self.assertEqual(len(os.listdir(self.cache)), 1)      # no answer kept; the part's script route is
        self.assertTrue(os.listdir(self.cache)[0].startswith('file-'))
        self.assertTrue(check.timed_out(row))                  # --only-timeouts takes it
        self.assertIn('1 TIMEOUT (1 of them a process ended by a signal, 0 out of time)', check.markdown([row], *check.blockers([row]))[2])

    def test_a_part_that_was_ended_is_held_with_its_reason(self):
        tool = stub(self.tmp.name, 'echo "$2" >> %s\nkill -9 $$\n' % os.path.join(self.tmp.name, 'calls'))
        row = check_with(tool, self.part, os.path.join(self.tmp.name, 'out'), timeout=30, cache=self.cache, document=True)
        self.assertEqual((row['result'], row['plugin']['gives']), ('TIMEOUT', 'not known'))
        self.assertTrue(check.timed_out(row))
        marks = sorted(os.listdir(self.cache))
        self.assertEqual(len(marks), 2)
        self.assertTrue(all(open(os.path.join(self.cache, m)).read().endswith(' ended') for m in marks))
        os.remove(os.path.join(self.tmp.name, 'calls'))
        row = check_with(tool, self.part, os.path.join(self.tmp.name, 'out'), timeout=30, cache=self.cache, document=True)
        self.assertFalse(os.path.exists(os.path.join(self.tmp.name, 'calls')))      # not started
        self.assertEqual(row['differences'], [check.check_assembly.ENDED_KEPT])
        self.assertEqual(row['plugin']['reason'], check.check_assembly.ENDED_KEPT)
        self.assertTrue(check.timed_out(row))                                       # a retry by hand takes it
        self.assertIn('1 TIMEOUT (1 of them a process ended by a signal, 0 out of time)', check.markdown([row], *check.blockers([row]))[2])
        check.clear_marks(self.cache, 30, retry=True)                               # --retry-timeouts starts everything
        self.assertEqual(os.listdir(self.cache), [])

    @unittest.skipUnless(os.path.isfile(os.path.join(ROOT, 'target', 'release', 'autodesk2sc')), 'needs the built autodesk2sc')
    def test_a_solidcraft_cli_ended_by_a_signal_is_no_result(self):
        """The built importer ends with ENDED when its solidcraft-cli was killed, and keeps nothing."""
        folder = os.path.join(self.tmp.name, 'bin'); killer(folder)
        env = os.environ.get('PATH'); os.environ['PATH'] = folder + os.pathsep + env
        self.addCleanup(lambda: os.environ.update(PATH=env))
        part = os.path.join(ROOT, 'tests', 'fixtures', 'bar.ipt')
        row = check_with(os.path.join(ROOT, 'target', 'release', 'autodesk2sc'), part, os.path.join(self.tmp.name, 'out'), timeout=60, cache=self.cache, document=True)
        self.assertEqual(row['result'], 'TIMEOUT')
        self.assertEqual(row['differences'], ["no result: SolidCraft's process was ended by signal 9 (out of memory at the run's cap?)"])
        self.assertEqual((row['plugin']['gives'], row['plugin']['reason']), ('not known', row['differences'][0]))
        self.assertTrue(os.path.exists(os.path.join(folder, 'calls')))
        self.assertEqual([f for _d, _s, fs in os.walk(self.cache) for f in fs if not f.startswith('file-')], [])      # no answer kept
        self.assertTrue(check.timed_out(row))


@unittest.skipUnless(shutil.which('solidcraft-cli'), 'needs solidcraft-cli')
class Fixtures(unittest.TestCase):
    def test_what_the_plugin_would_give(self):
        fixtures = os.path.join(ROOT, 'tests', 'fixtures')
        with tempfile.TemporaryDirectory() as tmp:
            rows = {}
            for n, name in enumerate(sorted(f for f in os.listdir(fixtures) if f.endswith('.ipt'))):
                rows[name] = check.check_one(n, os.path.join(fixtures, name), [fixtures], tmp, False, document=True)
        for name, r in rows.items():
            self.assertIn(r['plugin']['gives'], check.PLUGIN, name)
        for name in ('seitenteil.ipt', 'verbinder.ipt'):
            self.assertEqual((rows[name]['result'], rows[name]['plugin']['gives'], rows[name]['plugin']['reason']), ('EXACT', 'history', 'exact'))
        # SolidCraft 0.62.0 builds the same body on both routes: the two fillets as the file
        # has them, then the mirror (one body: the mirrored first step is a join), 0.30 % short
        # of the stored solid. So the plugin gives the exact body
        bar = rows['bar.ipt']
        self.assertEqual(bar['result'], 'DIFFERS')
        self.assertEqual((bar['plugin']['gives'], bar['plugin']['reason']), ('exact body', 'differs'))
        self.assertTrue(any(d.startswith('volume ') for d in bar['plugin']['differences']))
        self.assertEqual(bar['plugin']['document']['bodies'], 1)
        self.assertEqual(bar['differences'], bar['plugin']['differences'])
        self.assertEqual(check.routes(rows.values())[1:], ([], [], []))


@unittest.skipUnless(shutil.which('solidcraft-cli'), 'needs solidcraft-cli')
class Cache(unittest.TestCase):
    def test_second_run_does_not_ask_solidcraft_and_reports_the_same(self):
        import autodesk2sc
        part = os.path.join(ROOT, 'tests', 'fixtures', 'verbinder.ipt')
        with tempfile.TemporaryDirectory() as tmp:
            cache, empty = os.path.join(tmp, 'cache'), os.path.join(tmp, 'empty')
            os.makedirs(empty)
            def run(out, path=None):
                env = dict(os.environ, PATH=path) if path is not None else None
                r = subprocess.run([autodesk2sc.tool(), part, '-o', os.path.join(tmp, out), '--cache', cache], capture_output=True, text=True, env=env)
                report = os.path.join(tmp, out, 'verbinder.report.json')
                return r.returncode, json.load(open(report)) if os.path.exists(report) else None
            status, first = run('a')
            self.assertEqual((status, first['reference']['verdict']), (0, 'exact'))
            self.assertEqual(len(glob.glob(os.path.join(cache, '*.json'))), 2)      # the script and the STEP
            self.assertEqual(os.listdir(os.path.join(tmp, 'a')).count('running'), 0)
            self.assertEqual(run('b', path=empty), (0, first))      # no solidcraft-cli to ask: all from the cache
            for kept in glob.glob(os.path.join(cache, '*.json')): os.rename(kept, kept[:-5] + '.timeout')
            self.assertEqual(run('c')[0], 4)


@unittest.skipIf(os.name == 'nt', 'the stub is a shell script')
class OnlyTimeouts(unittest.TestCase):
    """--only-timeouts runs the parts of the last report that ran out of time, and only them, and
    writes the reports again with their rows replaced; it refuses rows of another importer."""
    REPORT = {'release': {'year': 2024}, 'loss': [], 'rebuild': {'ok': True}, 'reference': {'kind': 'stored solid', 'verdict': 'exact', 'differences': []}}

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        t = self.tmp.name
        self.parts, self.out, self.calls, self.slow = os.path.join(t, 'parts'), os.path.join(t, 'out'), os.path.join(t, 'calls'), os.path.join(t, 'slow')
        os.makedirs(self.parts)
        for name in ('a.ipt', 'b.ipt', 'heavy.ipt', 'plug.ipt'): open(os.path.join(self.parts, name), 'wb').close()
        open(self.slow, 'w').close()
        # heavy.ipt is slow on the script route and plug.ipt on the plugin's while the file `slow` is there
        self.tool = stub(t, 'n=$(basename "$1" .ipt); echo "$n $2" >> %s\n'
                            'if [ "$2" = --as-plugin ]; then d=$4; [ "$n" = plug ] && [ -e %s ] && sleep 60\n'
                            '  mkdir -p "$d"; echo \'{"gives": "history", "reason": "exact"}\' > "$d/$n.plugin.json"; exit 0; fi\n'
                            '[ "$n" = heavy ] && [ -e %s ] && sleep 60\n'
                            'mkdir -p "$3"; echo \'%s\' > "$3/$n.report.json"\n' % (self.calls, self.slow, self.slow, json.dumps(self.REPORT)))
        self.env = os.environ.get('AUTODESK2SC'); os.environ['AUTODESK2SC'] = self.tool
        self.addCleanup(lambda: os.environ.pop('AUTODESK2SC') if self.env is None else os.environ.update(AUTODESK2SC=self.env))

    def run_check(self, *more, timeout=2, cache=False):
        check.main([self.parts, '--out', self.out, '--no-pictures', '--jobs', '4', '--timeout', str(timeout)] + ([] if cache else ['--no-cache']) + list(more))
        with open(os.path.join(self.out, 'check-report.json')) as f: return {r['part']: r for r in json.load(f)}

    def with_cache(self):
        cache = os.path.join(self.tmp.name, 'cache', 'build'); os.makedirs(cache)
        def run_all(paths, tops, out, *more, **named):
            return [{'assembly': os.path.basename(p), 'file': p, 'set': 'files', 'result': 'ASSEMBLY EXACT', 'differences': [], 'left_out': {}, 'loss_codes': {},
                     'bodies': {}, 'seconds': 1, 'totals': {'occurrences': 2, 'placed': 2}} for p in paths], 0, {}
        for patch in (unittest.mock.patch.object(check, 'answers_folder', return_value=cache), unittest.mock.patch.object(check.check_assembly, 'run_all', run_all),
                      unittest.mock.patch.object(check, 'ROOT', self.tmp.name)):      # no report of this checkout's out/ is read
            patch.start(); self.addCleanup(patch.stop)
        return cache, lambda: sorted(m for m in os.listdir(cache) if m.endswith('.timeout'))

    def read(self, name):
        with open(os.path.join(self.out, name)) as f: return f.read()

    def test_one_run_keeps_its_timeouts_and_the_next_does_not_start_them(self):
        """What a run marks holds for the runs after it (the marks are cleared once, before the
        parts), and the run names its new timeouts."""
        cache, marks = self.with_cache()
        open(os.path.join(self.parts, 'x.iam'), 'wb').close()
        os.remove(self.slow)
        self.run_check(cache=True)                           # every part has a result
        self.assertEqual(marks(), [])
        self.assertIn('New timeouts: not known', self.read('check-run.log'))
        open(self.slow, 'w').close()
        self.run_check(cache=True)                           # heavy and plug run out of time, once
        self.assertEqual(len(marks()), 3)                    # heavy: both routes; plug: the plugin's
        log = self.read('check-run.log')
        self.assertIn('New timeouts (parts that had a result in the run before and are TIMEOUT now): 2\n- `heavy.ipt`: was EXACT\n- `plug.ipt` (plugin): was plugin gave history\n', log)
        self.assertNotIn(' kept (', log.splitlines()[0])
        md = self.read('check-report.md')
        self.assertIn('- `heavy.ipt`: was EXACT', md)
        self.assertIn('New timeouts (assemblies that had a result in the run before and are TIMEOUT now): none', md)
        self.assertIn('New timeouts (assemblies that had a result in the run before and are TIMEOUT now): none', self.read('check-assemblies.md'))
        run = json.loads(self.read('check-report.run.json'))
        self.assertEqual((run['new_timeouts'], run['not_started'], run['marks']),
                         ([{'file': 'heavy.ipt', 'before': 'EXACT'}, {'file': 'plug.ipt', 'route': 'plugin', 'before': 'plugin gave history'}], 0, True))
        self.assertEqual(json.loads(self.read('check-assemblies.run.json'))['new_timeouts'], [])
        os.remove(self.calls); os.remove(self.slow)
        rows = self.run_check(cache=True)                    # the parts would be fast now: they are not started
        with open(self.calls) as f: self.assertEqual(sorted(l.strip() for l in f), ['a --as-plugin', 'a -o', 'b --as-plugin', 'b -o', 'plug -o'])
        self.assertEqual((rows['heavy.ipt']['result'], rows['plug.ipt']['result'], rows['plug.ipt']['plugin']['gives']), ('TIMEOUT', 'EXACT', 'not known'))
        self.assertEqual(rows['heavy.ipt']['differences'], [check.check_assembly.KEPT])
        self.assertEqual(len(marks()), 3)
        log = self.read('check-run.log')
        self.assertTrue(log.startswith('# check: 4 parts (then 1 assemblies), 1 kept (timed out before, not started), '), log)
        self.assertIn('\nnot started (timed out before): 1\n', log)
        self.assertIn('TIMEOUT now): none', log)             # a timeout of the run before is no new one
        run = json.loads(self.read('check-report.run.json'))
        self.assertEqual((run['new_timeouts'], run['not_started']), ([], 1))
        # by hand, for a task about speed: the pass starts them, and what finishes is off the list
        again = self.run_check('--only-timeouts', cache=True)
        self.assertEqual((again['heavy.ipt']['result'], again['plug.ipt']['plugin']['gives'], marks()), ('EXACT', 'history', []))
        os.remove(self.calls)
        self.run_check(cache=True)
        with open(self.calls) as f: self.assertEqual(len(f.readlines()), 8)

    def test_a_timeout_of_a_report_before_this_rule_is_kept_without_another_attempt(self):
        cache, marks = self.with_cache()
        self.run_check()                                     # a run that kept nothing (--no-cache)
        self.assertEqual(marks(), [])
        run = json.loads(self.read('check-report.run.json')); self.assertFalse(run['marks'])
        os.remove(self.calls); os.remove(self.slow)
        rows = self.run_check(cache=True)
        with open(self.calls) as f: self.assertEqual(sorted(l.strip() for l in f), ['a --as-plugin', 'a -o', 'b --as-plugin', 'b -o', 'plug -o'])
        self.assertEqual(rows['heavy.ipt']['differences'], [check.check_assembly.KEPT])
        self.assertEqual(len(marks()), 3)
        self.assertIn('1 kept (timed out before, not started)', self.read('check-run.log').splitlines()[0])
        # --retry-timeouts is a whole run that starts every file
        rows = self.run_check('--retry-timeouts', cache=True)
        self.assertEqual((rows['heavy.ipt']['result'], rows['plug.ipt']['plugin']['gives'], marks()), ('EXACT', 'history', []))

    def test_only_the_parts_that_ran_out_of_time_run_again(self):
        first = self.run_check()
        self.assertEqual(first['heavy.ipt']['result'], 'TIMEOUT')
        self.assertEqual((first['plug.ipt']['result'], first['plug.ipt']['plugin']['gives']), ('EXACT', 'not known'))
        self.assertEqual([check.timed_out(first[p]) for p in sorted(first)], [False, False, True, True])
        os.remove(self.slow); os.remove(self.calls)
        again = self.run_check('--only-timeouts', timeout=30)
        with open(self.calls) as f: self.assertEqual(sorted({l.split()[0] for l in f}), ['heavy', 'plug'])
        self.assertEqual((again['heavy.ipt']['result'], again['plug.ipt']['plugin']['gives']), ('EXACT', 'history'))
        self.assertEqual((again['a.ipt'], again['b.ipt']), (first['a.ipt'], first['b.ipt']))
        with open(os.path.join(self.out, 'check-report.md')) as f: md = f.read()
        self.assertIn('4 parts: 4 EXACT', md); self.assertIn('plugin would give: 4 history', md)
        with open(os.path.join(self.out, 'check-report.html')) as f: self.assertIn('4 Inventor parts', f.read())
        with open(os.path.join(self.out, 'check-run.log')) as f: log = f.read()
        self.assertTrue(log.startswith('# check: 2 parts, only the timeouts of the last report (4 parts), '), log)
        self.assertIn('retried 2 parts that ran out of time: 2 no longer do, 0 still do', log)
        with open(os.path.join(self.out, 'check-report.run.json')) as f: run = json.load(f)
        self.assertEqual((run['importer'], run['timeout'], run['parts'], run['retries'][0]['parts']), (check.importer_hash(), 2, 4, 2))
        # nothing ran out of time now: nothing runs, the reports stay the same
        os.remove(self.calls)
        self.assertEqual(self.run_check('--only-timeouts'), again)
        self.assertFalse(os.path.exists(self.calls))

    def test_the_new_timeouts_alone_are_started_once_more(self):
        """--only-new-timeouts: the files that the last run's record lists as its new timeouts are
        started again; a file kept from a run before stays kept."""
        cache, marks = self.with_cache()
        os.remove(self.slow)
        self.run_check(cache=True)                           # every part has a result
        open(self.slow, 'w').close()
        self.run_check(cache=True)                           # heavy and plug run out of time
        self.assertEqual(len(marks()), 3)
        record = os.path.join(self.out, 'check-report.run.json')

        def listed(found):                                   # the record's list says which timeouts are new
            run = json.loads(self.read('check-report.run.json'))
            with open(record, 'w') as f: json.dump(dict(run, new_timeouts=found), f)
        listed([{'file': 'heavy.ipt', 'before': 'EXACT'}])   # as if plug.ipt were kept from a run before
        os.remove(self.slow); os.remove(self.calls)
        again = self.run_check('--only-new-timeouts', cache=True)
        with open(self.calls) as f: self.assertEqual(sorted({l.split()[0] for l in f}), ['heavy'])
        self.assertEqual((again['heavy.ipt']['result'], again['plug.ipt']['plugin']['gives'], len(marks())), ('EXACT', 'not known', 1))
        self.assertTrue(self.read('check-run.log').startswith('# check: 1 parts, only the new timeouts of the last report (4 parts), '))
        self.assertEqual(json.loads(self.read('check-report.run.json'))['new_timeouts'],
                         [{'file': 'plug.ipt', 'route': 'plugin', 'before': 'plugin gave history'}])     # what still ran out of time
        listed([]); os.remove(self.calls)
        self.assertEqual(self.run_check('--only-new-timeouts', cache=True), again)       # none is new: nothing is started
        self.assertFalse(os.path.exists(self.calls)); self.assertEqual(len(marks()), 1)
        listed(None)                                         # that run had no report before it to compare with
        with self.assertRaises(SystemExit) as stop: self.run_check('--only-new-timeouts', cache=True)
        self.assertIn('new timeouts are not known', str(stop.exception))

    def test_each_part_and_the_run_carry_their_time(self):
        """Where a run's time went is read from its rows: each route's seconds, and the phase's in the record."""
        first = self.run_check()
        self.assertGreaterEqual(first['heavy.ipt']['seconds'], 2)       # killed at the limit
        self.assertLess(first['a.ipt']['seconds'], 2)
        self.assertGreaterEqual(first['plug.ipt']['plugin']['seconds'], 1)      # the plugin's route, apart from the script's
        self.assertLess(first['plug.ipt']['seconds'], 2)
        with open(os.path.join(self.out, 'check-report.run.json')) as f: run = json.load(f)
        self.assertGreaterEqual(run['seconds'], 2); self.assertIn('started', run)
        with open(os.path.join(self.out, 'check-report.md')) as f: md = f.read()
        self.assertIn('Time per part: median ', md)
        self.assertIn('the 2 at the limit took ', md)
        with open(os.path.join(self.out, 'check-run.log')) as f: self.assertIn('time per part: median ', f.read())
        os.remove(self.slow)
        self.run_check('--only-timeouts', timeout=30)
        with open(os.path.join(self.out, 'check-report.run.json')) as f: again = json.load(f)
        self.assertEqual((again['seconds'], again['started']), (run['seconds'], run['started']))      # the full run's
        self.assertIn('seconds', again['retries'][0])

    def test_rows_without_a_time_are_left_out_of_the_times(self):
        self.assertEqual(check.times([{'result': 'EXACT'}], 300), '')       # a report written before the time was kept
        rows = [{'result': 'EXACT', 'seconds': 0.1}] * 99 + [{'result': 'TIMEOUT', 'seconds': 300.0, 'plugin': {'seconds': 0.0}}]
        self.assertEqual(check.times(rows, 300), 'time per part: median 0.10 s, 90 % 0.1 s, max 300 s; 310 s in all, 97 % of it in the slowest 1; the 1 at the limit took 300 s')

    def test_rows_of_another_importer_or_set_are_not_mixed(self):
        self.run_check()
        with open(self.tool, 'a') as f: f.write('# another build\n')
        with self.assertRaises(SystemExit) as e: self.run_check('--only-timeouts')
        self.assertIn('another importer binary', str(e.exception.code))
        self.run_check()
        open(os.path.join(self.parts, 'c.ipt'), 'wb').close()
        with self.assertRaises(SystemExit) as e: self.run_check('--only-timeouts')
        self.assertIn('another set of parts', str(e.exception.code))
        self.run_check()
        with self.assertRaises(SystemExit) as e: self.run_check('--only-timeouts', '--no-document')
        self.assertIn('plugin column', str(e.exception.code))
        os.remove(os.path.join(self.out, 'check-report.run.json'))
        with self.assertRaises(SystemExit) as e: self.run_check('--only-timeouts')
        self.assertIn('check-report.run.json', str(e.exception.code))


class Kinds(unittest.TestCase):
    """A run checks the assemblies after the parts and reports each kind apart, by its title, never
    in one total; --only-timeouts checks again only the assemblies that ran out of time (the
    assemblies' own check is tests/test_check_assembly.py: here it is a stand-in)."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        t = self.tmp.name
        self.files, self.out = os.path.join(t, 'files'), os.path.join(t, 'out')
        os.makedirs(os.path.join(self.files, 'OldVersions'))
        for name in ('a.ipt', 'x.iam', 'y.iam', os.path.join('OldVersions', 'x.iam')): open(os.path.join(self.files, name), 'wb').close()
        tool = stub(t, 'n=$(basename "$1" .ipt); mkdir -p "$3"; echo \'%s\' > "$3/$n.report.json"\n' % json.dumps(OnlyTimeouts.REPORT))
        env = os.environ.get('AUTODESK2SC'); os.environ['AUTODESK2SC'] = tool
        self.addCleanup(lambda: os.environ.pop('AUTODESK2SC') if env is None else os.environ.update(AUTODESK2SC=env))
        self.slow, self.calls = {'y.iam'}, []
        real = check.check_assembly.run_all
        check.check_assembly.run_all = self.run_all
        self.addCleanup(lambda: setattr(check.check_assembly, 'run_all', real))

    def run_all(self, paths, tops, out, jobs, timeout, cache=None, say=print, keep=False, plugin=False, numbers=None, recheck=False, retry=False, confirm=False, control=None):
        self.calls.append((list(numbers), [os.path.basename(p) for p in paths], plugin))
        rows = []
        for p in paths:
            r = {'assembly': os.path.basename(p), 'file': p, 'set': 'files', 'result': 'TIMEOUT' if os.path.basename(p) in self.slow else 'ASSEMBLY EXACT',
                 'differences': [], 'left_out': {}, 'loss_codes': {}, 'bodies': {}, 'seconds': 1, 'totals': {'occurrences': 2, 'placed': 2}}
            say('%-20s %5.0f s  %s' % (r['result'], 1, r['assembly'])); rows.append(r)
        return rows, 0, {}

    def run_check(self, *more):
        with contextlib.redirect_stdout(io.StringIO()):
            check.main([self.files, '--out', self.out, '--no-cache', '--no-pictures', '--no-document', '--jobs', '2'] + list(more))
        read = lambda name: open(os.path.join(self.out, name), encoding='utf-8').read()
        return read('check-report.md'), read('check-report.html'), json.loads(read('check-report.json')), json.loads(read('check-assemblies.json'))

    def test_both_kinds_apart(self):
        md, page, parts, asm = self.run_check()
        lines = md.splitlines()
        self.assertEqual(lines[2], 'Parts (.ipt): 1 parts: 1 EXACT')
        self.assertEqual(lines[4], 'Assemblies (.iam): 2 assemblies: 1 ASSEMBLY EXACT, 1 TIMEOUT')      # OldVersions left out
        self.assertLess(md.index('## Parts (.ipt)'), md.index('## Assemblies (.iam)'))
        self.assertNotIn('3 ', lines[2] + lines[4])                     # no total over both
        self.assertEqual([r['part'] for r in parts], ['a.ipt'])          # check-report.json stays the parts' list
        self.assertEqual([r['assembly'] for r in asm], ['x.iam', 'y.iam'])
        self.assertIn('<h2 id="parts"', page); self.assertIn('<h2 id="assemblies"', page)
        self.assertIn('<a href="#assemblies"><b>Assemblies (.iam)</b></a>: 2 assemblies: 1 ASSEMBLY EXACT, 1 TIMEOUT', page)
        log = open(os.path.join(self.out, 'check-run.log')).read()
        self.assertTrue(log.startswith('# check: 1 parts (then 2 assemblies), '), log)
        self.assertIn('report: ', log)                                   # the parts' log is finished before the assemblies start
        record = json.load(open(os.path.join(self.out, 'check-assemblies.run.json')))
        self.assertEqual((record['importer'], record['plugin'], record['assemblies'], record['sample']), (check.importer_hash(), False, 2, False))
        self.assertEqual(json.load(open(os.path.join(self.out, 'check-report.run.json')))['assemblies'], 2)
        # only the assembly that ran out of time is checked again, under its own number
        self.slow, self.calls = set(), []
        md, page, parts, again = self.run_check('--only-timeouts')
        self.assertEqual(self.calls, [([1], ['y.iam'], False)])
        self.assertEqual([r['result'] for r in again], ['ASSEMBLY EXACT'] * 2)
        self.assertEqual(again[0], asm[0])
        self.assertIn('Assemblies (.iam): 2 assemblies: 2 ASSEMBLY EXACT', md)
        record = json.load(open(os.path.join(self.out, 'check-assemblies.run.json')))
        self.assertEqual((record['retries'][0]['assemblies'], record['retries'][0]['still']), (1, 0))
        # their rows are not mixed with those of another plugin setting
        with self.assertRaises(SystemExit) as e: self.run_check('--only-timeouts', '--plugin')
        self.assertIn('plugin column setting (--plugin)', str(e.exception.code))

    def test_without_assemblies(self):
        md, page, parts, asm = self.run_check()
        md = self.run_check('--no-assemblies')[0]
        self.assertIn('Assemblies (.iam): not checked in this run (--no-assemblies)', md)
        self.assertNotIn('## Assemblies', md)
        self.calls = []
        self.run_check('--only-assemblies', '--assembly-sample', '1')
        self.assertEqual(len(self.calls[0][1]), 1)
        self.assertTrue(json.load(open(os.path.join(self.out, 'check-assemblies.run.json')))['sample'])


def untimed(v):
    """A reply of solidcraft-cli without its timings (`ms`)."""
    if isinstance(v, dict): return {k: untimed(x) for k, x in v.items() if k != 'ms'}
    if isinstance(v, list): return [untimed(x) for x in v]
    return v


def other_component(c, emit):
    """Other properties of the part's component: free ones and fields (a document's in its `metadata`)."""
    c['properties'] = {'Designer': 'Somebody Else'}
    (c if emit == 'script' else c.setdefault('metadata', {})).update(material='Steel', description='other')


def no_component(c, emit):
    """None (a script's command must set something: it clears the material)."""
    for k in ('properties', 'material', 'part_number', 'description', 'revision', 'metadata'): c.pop(k, None)
    if emit == 'script': c['material'] = ''


@unittest.skipUnless(shutil.which('solidcraft-cli'), 'needs solidcraft-cli')
class CacheKey(unittest.TestCase):
    """The key of a kept answer leaves the file properties out (`autodesk2sc --cache-key`), the
    design's and the part component's: proven here that SolidCraft answers the same with other
    properties, apart from the timings. The script keeps its metadata commands (with other
    values or none), so step numbers stay."""
    PARTS = ('bar.ipt', 'seitenteil.ipt', 'verbinder.ipt', os.path.join('nist', 'INV_nist_ftc_11_asme1_2021.ipt'))

    def test_other_file_properties_give_the_same_answer_and_key(self):
        import autodesk2sc
        with tempfile.TemporaryDirectory() as tmp:
            for part in self.PARTS:
                name = os.path.splitext(os.path.basename(part))[0]
                for emit in ('script', 'document'):
                    subprocess.run([autodesk2sc.tool(), os.path.join(ROOT, 'tests', 'fixtures', part), '--no-run', '--emit', emit, '-o', tmp], capture_output=True, check=True)
                    src = os.path.join(tmp, name + ('.json' if emit == 'script' else '.document.json'))
                    with open(src, encoding='utf-8') as f: original = json.load(f)
                    meta = lambda v: v[0]['params'] if emit == 'script' else v
                    self.assertIn('metadata' if emit == 'document' else 'values', meta(original), part)
                    # the component's properties: a script's component.metadata.set, a document's
                    # component's own metadata and free properties
                    if emit == 'script':
                        at = [c['command'] for c in original].index('component.metadata.set')
                        own = lambda v: v[at]['params']
                    else:
                        own = lambda v: v['components'][0]
                    self.assertIn('properties', own(original), part)
                    variants = []
                    for n, change in enumerate((lambda m: m.update(values=dict(m['values'], author='Somebody Else', description='other')) if emit == 'script' else m['metadata'].update(author='Somebody Else'),
                                                lambda m: m.update(values={}) if emit == 'script' else m.pop('metadata'),
                                                lambda v: other_component(own(v), emit),
                                                lambda v: no_component(own(v), emit))):
                        v = json.loads(json.dumps(original)); change(meta(v) if n < 2 else v)
                        path = os.path.join(tmp, '%s.%d.%s.json' % (name, n, emit))
                        with open(path, 'w', encoding='utf-8') as f: json.dump(v, f, indent=1)
                        variants.append(path)
                    keys = subprocess.run([autodesk2sc.tool(), '--cache-key', 'run ' + emit, src] + variants, capture_output=True, text=True, check=True).stdout.split('\n')
                    self.assertEqual(len({k.split(' ')[0] for k in keys if k}), 1, (part, emit, keys))
                    answers = [self.answer(tmp, p, emit) for p in [src] + variants]
                    for got in answers[1:]: self.assertEqual(got, answers[0], (part, emit))

    def answer(self, tmp, path, emit):
        """What the check reads of solidcraft-cli's answer: the exit status, the error and the
        measuring reply of the design it saved (script), or the reply for the document."""
        if emit == 'document':
            r = subprocess.run([check.autodesk2sc.CLI, 'eval', path], capture_output=True, text=True, cwd=tmp)
            return r.returncode, untimed(json.loads(r.stdout)) if r.returncode == 0 else r.stderr
        design = path[:-5] + '.sc'
        r = subprocess.run([check.autodesk2sc.CLI, 'run', path, '--save', design, '--quiet'], capture_output=True, text=True, cwd=tmp)
        if r.returncode: return r.returncode, r.stderr
        e = subprocess.run([check.autodesk2sc.CLI, 'eval', design], capture_output=True, text=True, cwd=tmp)
        return 0, untimed(json.loads(e.stdout))


if __name__ == '__main__':
    unittest.main()
