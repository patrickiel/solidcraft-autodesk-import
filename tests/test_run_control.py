"""How many files a run checks at once, changed while it runs (tools/run_control.py), with waits
and small child processes instead of SolidCraft; the server of tools/progress.py --serve."""
import contextlib, http.client, io, json, os, random, socket, subprocess, sys, tempfile, threading, time, unittest
from unittest import mock
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import check_assembly, progress, run_control
from run_control import Gate, Run, ask, view

RUN = """import sys, time
sys.path.insert(0, %r)
import run_control
run_control.EVERY = 0.02
with run_control.Run() as control:
    control.begin(sys.argv[1], 'Inventor', 2, 6, ['parts'])
    control.stage('parts'); print('going', flush=True)
    with control.pool() as pool: pool.map(lambda i: time.sleep(0.05), range(int(sys.argv[2])), control.files)
""" % os.path.join(ROOT, 'tools')


def until(what, seconds=10):
    end = time.time() + seconds
    while not what():
        if time.time() > end: raise AssertionError('not within %d s' % seconds)
        time.sleep(0.005)


class Work:
    """Counts what runs at a time and how often each item was done."""
    def __init__(self, seconds=0.0): self.lock, self.now, self.most, self.done, self.seconds = threading.Lock(), 0, 0, [], seconds

    def __call__(self, item):
        with self.lock: self.now += 1; self.most = max(self.most, self.now)
        time.sleep(self.seconds)
        with self.lock: self.now -= 1; self.done.append(item)
        return item * item


class Folder(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(); self.addCleanup(tmp.cleanup); self.out = tmp.name
        for name, value in (('EVERY', 0.02), ('BEAT', 0.05)):
            p = mock.patch.object(run_control, name, value); p.start(); self.addCleanup(p.stop)

    def run_of(self, jobs=2, stages=('parts',), timeouts=False, folder=None):
        control = Run(); self.addCleanup(control.__exit__); self.log = []
        control.begin(folder or self.out, 'Inventor', jobs, 6, list(stages), timeouts)
        control.stage(stages[0]); control.speak(self.log.append)
        return control

    def wish(self, control, jobs):
        wish = ask(control.folder, control.id, jobs)
        until(lambda: view(control.folder).get('wish') == wish)

    def raw(self, text):
        with open(os.path.join(self.out, run_control.WISH), 'w') as f: f.write(text)


class Gates(unittest.TestCase):
    def test_first_come_first_served_and_never_above_the_limit(self):
        gate, order, threads = Gate(0), [], []
        for i in range(8):
            def work(i=i):
                with gate: order.append(i); self.assertLessEqual(gate.running, 1)
            t = threading.Thread(target=work); t.start(); threads.append(t)
            until(lambda: len(gate.waiting) == i + 1)
        gate.set_limit(1)
        for t in threads: t.join(10)
        self.assertEqual((order, gate.running, len(gate.waiting)), (list(range(8)), 0, 0))

    def test_an_exception_gives_the_slot_back(self):
        gate = Gate(1)
        for _ in range(3):
            with self.assertRaises(KeyError):
                with gate: raise KeyError
        self.assertEqual(gate.running, 0)
        with self.assertRaises(ValueError): gate.release()

    def test_a_failing_look_before_admission_leaves_no_one_in_the_queue(self):
        def broken(): raise OSError
        gate = Gate(1, broken)
        with self.assertRaises(OSError): gate.acquire()
        gate.before = None
        with gate: pass
        self.assertEqual((gate.running, len(gate.waiting)), (0, 0))


class Numbers(unittest.TestCase):
    def test_the_rule(self):
        number = run_control.number
        self.assertEqual(number(None, 6, 4, None), (4, 4))             # no --jobs: at most the ceiling
        self.assertEqual(number(6, 6, 4, None), (6, 4))                # --jobs as given, above it too
        self.assertEqual(number(2, 6, 4, 6), (4, 4))                   # the slider: at most the ceiling
        self.assertEqual(number(6, 6, 4, 0), (0, 4))
        self.assertEqual(number(2, 6, 6, 5, timeouts=True), (2, 2))    # a timeout pass: never above its --jobs
        self.assertEqual(number(None, 6, 6, 5, timeouts=True), (5, 6))

    def test_what_a_wish_is(self):
        self.assertEqual([v for v in (0, 6, -1, 7, True, False, 2.0, '2', None, [2]) if run_control.valid(v)], [0, 6])


class Runs(Folder):
    def test_random_changes_every_item_once_with_the_results_of_a_fixed_number(self):
        items, rnd = list(range(150)), random.Random(7)
        fixed = run_control.Pool(2, ()) ; gate = Gate(2)
        with fixed as pool: expected = pool.map(Work(), items, gate)
        control, work, stop = self.run_of(), Work(0.004), threading.Event()

        def change():
            while not stop.is_set(): ask(self.out, control.id, rnd.randint(0, 6)); time.sleep(rnd.random() * 0.03)
            ask(self.out, control.id, 6)
        t = threading.Thread(target=change); t.start()
        threading.Timer(0.8, stop.set).start()
        with control.pool() as pool: rows = pool.map(work, items, control.files)
        stop.set(); t.join()
        self.assertEqual(rows, expected)
        self.assertEqual(sorted(work.done), items)
        self.assertLessEqual(work.most, 6)
        self.assertEqual((control.files.running, work.now), (0, 0))

    def test_lowered_it_drains_and_stays_below_and_a_pause_resumes(self):
        control, work = self.run_of(6), Work(0.03)
        with control.pool() as pool:
            t = threading.Thread(target=pool.map, args=(work, list(range(120)), control.files)); t.start()
            until(lambda: work.now == 6)
            self.wish(control, 2)
            until(lambda: control.files.running <= 2)
            with work.lock: work.most = work.now
            time.sleep(0.2)
            self.assertLessEqual(work.most, 2)
            self.wish(control, 0)
            until(lambda: work.now == 0)
            done = len(work.done); time.sleep(0.15)
            self.assertEqual(len(work.done), done)
            until(lambda: 'paused' in view(self.out)['text'])
            self.wish(control, 5)
            until(lambda: work.now == 5)
            t.join(20)
        self.assertEqual(sorted(work.done), list(range(120)))
        self.assertEqual([l.split()[2] for l in self.log], ['2', '0', '5'])

    def test_what_still_runs_is_said(self):
        control, hold = self.run_of(4), threading.Event()
        with control.pool() as pool:
            t = threading.Thread(target=pool.map, args=(lambda i: hold.wait(10), list(range(6)), control.files)); t.start()
            until(lambda: control.files.running == 4)
            self.wish(control, 2)
            self.assertEqual(view(self.out)['text'], 'You chose 2: 4 still running, going down to 2.')
            hold.set(); t.join(10)

    def test_a_bad_file_keeps_the_number_with_one_warning(self):
        control = self.run_of(2); self.wish(control, 3)
        for bad in ('', '{"run": ', '[]', '{}', '[' * 60000, 'x' * 70000, json.dumps({'run': control.id, 'id': 'a', 'jobs': 7}), json.dumps({'run': control.id, 'id': 'b', 'jobs': True}),
                    json.dumps({'run': control.id, 'id': 'c', 'jobs': 1.0}), json.dumps({'run': control.id, 'id': 'd', 'jobs': -1})):
            self.raw(bad)
            until(lambda: view(self.out)['warning'])
            time.sleep(0.06)
            self.assertEqual(control.files.limit, 3, bad[:40])
        os.remove(os.path.join(self.out, run_control.WISH))
        until(lambda: 'missing' in (view(self.out)['warning'] or ''))
        warned = [l for l in self.log if 'warning' in l]
        self.assertEqual(len(warned), len(set(zip(warned, warned[1:]))) + 1)      # never the same twice in a row
        self.assertLessEqual(len(warned), 11)
        self.wish(control, 4)
        self.assertEqual((control.files.limit, view(self.out)['warning']), (4, None))

    def test_writers_at_the_same_time_leave_a_whole_file(self):
        control = self.run_of(2)
        threads = [threading.Thread(target=lambda n=n: [ask(self.out, control.id, n) for _ in range(40)]) for n in range(6)]
        for t in threads: t.start()
        while any(t.is_alive() for t in threads): self.assertIn(run_control.read_wish(self.out)['jobs'] if os.path.exists(os.path.join(self.out, run_control.WISH)) else 0, range(6))
        until(lambda: view(self.out)['wish'] == run_control.read_wish(self.out)['id'])
        self.assertFalse([l for l in self.log if 'warning' in l])
        self.assertFalse([n for n in os.listdir(self.out) if n.endswith('.tmp') and 'control' in n])

    def test_a_wish_of_an_old_run_is_ignored(self):
        first = self.run_of(2); self.wish(first, 0); first.__exit__()
        self.assertFalse(view(self.out)['live'])
        with self.assertRaises(LookupError): ask(self.out, first.id, 3)
        second = self.run_of(2); time.sleep(0.1)
        self.assertEqual((second.files.limit, self.log, view(self.out)['warning']), (2, [], None))
        with self.assertRaises(LookupError): ask(self.out, first.id, 3)

    def test_a_timeout_pass_and_the_stages_ceilings(self):
        late = self.run_of(2, timeouts=True); self.wish(late, 6)
        self.assertEqual(late.files.limit, 2)
        self.assertIn('the --jobs of this pass', self.log[-1])
        late.__exit__()
        control = self.run_of(6, ('parts', 'assemblies')); self.wish(control, 5)
        self.assertEqual((control.files.limit, view(self.out)['numbers']), (5, {'parts': 5, 'assemblies': 4}))
        control.stage('assemblies')
        self.assertEqual((control.files.limit, control.slots.limit, view(self.out)['max']), (4, 4, 4))

    def test_jobs_above_a_ceiling_stay_and_are_named(self):
        control = self.run_of(6, ('assemblies',))
        self.assertEqual(control.slots.limit, 6)
        self.assertIn('--jobs 6 as given, above the 4 advised for assemblies', self.log[0])

    def test_two_runs_in_one_folder_and_runs_in_two(self):
        first = self.run_of(2)
        second = self.run_of(3)
        self.assertIn('another run reports', self.log[0])
        self.wish(first, 1); time.sleep(0.08)
        self.assertEqual(second.files.limit, 3)
        with tempfile.TemporaryDirectory() as other:
            third = self.run_of(4, folder=other); self.wish(first, 5); time.sleep(0.08)
            self.assertEqual((first.files.limit, third.files.limit), (5, 4))
            third.__exit__()

    def test_a_killed_run_is_not_going(self):
        p = subprocess.Popen([sys.executable, '-c', RUN, self.out, '1000'], stdout=subprocess.PIPE, text=True)
        self.addCleanup(p.stdout.close)
        self.assertIsNone(run_control.going(self.out))             # no word of a run
        p.stdout.readline(); self.assertTrue(view(self.out)['live'])
        self.assertIs(run_control.going(self.out), True)
        p.kill(); p.wait()
        self.assertIn('is gone', view(self.out)['text'])
        self.assertIs(run_control.going(self.out), False)          # it never said it ended: the page shows it stopped
        state = run_control.read_json(os.path.join(self.out, run_control.STATE))
        run_control.write_json(os.path.join(self.out, run_control.STATE), dict(state, pid=os.getpid()))      # the number used again
        self.assertFalse(view(self.out)['live'])
        self.assertIs(run_control.going(self.out), False)
        run_control.write_json(os.path.join(self.out, run_control.STATE), dict(state, ended=True))
        self.assertIs(run_control.going(self.out), False)
        for broken in ('{', '{}', '{"ended": false, "pid": "x"}', '{"ended": false, "pid": 1e99}'):
            with open(os.path.join(self.out, run_control.STATE), 'w') as f: f.write(broken)
            self.assertFalse(view(self.out)['live'])

    def test_ended_while_paused(self):
        control = self.run_of(1); self.wish(control, 0)

        def waits():
            with control.slots: pass
        with self.assertRaises(KeyboardInterrupt):
            with control.pool() as pool:
                gate = Gate(2)
                def work(i):
                    if i: raise KeyboardInterrupt
                    waits()
                pool.map(work, [1, 0], gate)

    def test_the_terminal(self):
        def jobs(*argv):
            with contextlib.redirect_stdout(io.StringIO()) as text: code = run_control.command(list(argv), self.out)
            return code, text.getvalue()
        self.assertIn('No run', jobs()[1])
        self.assertIn('no run is going', jobs('3')[0])
        control = self.run_of(2)
        self.assertIn('Started with 2', jobs()[1])
        code, text = jobs('4')
        self.assertEqual((code, control.files.limit), (0, 4)); self.assertIn('Picked up by the run at', text)
        for bad in ('7', '-1', 'x', '2.0', '\u0663'): self.assertIn('usage', jobs(bad)[0])
        self.assertEqual(control.files.limit, 4)


class Waiting(Folder):
    def test_waiting_at_the_gate_is_not_the_files_time(self):
        control = self.run_of(1, ('assemblies',)); self.wish(control, 0)
        checker = check_assembly.Checker(1, 0.4, slots=control.slots)
        clock, got = check_assembly.Clock(0.4), []
        t = threading.Thread(target=lambda: got.append(checker.run([sys.executable, '-c', 'print(1)'], clock))); t.start()
        time.sleep(0.8); self.assertFalse(got)
        self.wish(control, 1); t.join(10)
        self.assertEqual(got[0][0][1].strip(), '1'); self.assertLess(clock.used(), 0.4)

    def test_nor_is_waiting_for_a_part_another_assembly_measures_once_let_in(self):
        step = os.path.join(self.out, 'p.stp'); open(step, 'w').write('x')
        gate = Gate(0); checker = check_assembly.Checker(1, 0.5, slots=gate); got = []
        cli = os.path.join(self.out, 'cli'); open(cli, 'w').write('#!/bin/sh\nprintf \'{"bodies": []}\' > "$4"\n'); os.chmod(cli, 0o755)

        def one():
            try: got.append(checker.part(step, check_assembly.Clock(0.5)))
            except Exception as x: got.append(x)
        with mock.patch.object(check_assembly.autodesk2sc, 'CLI', cli):
            threads = [threading.Thread(target=one) for _ in range(2)]
            for t in threads: t.start()
            time.sleep(1.2); self.assertFalse(got)
            gate.set_limit(1)
            for t in threads: t.join(10)
        self.assertEqual([g.get('error') for g in got], ['no body measured'] * 2)


class Left(Folder):
    def test_the_time_left_follows_the_changes(self):
        now = progress.datetime.datetime(2026, 1, 1, 10, 30)
        path = os.path.join(self.out, 'check-run.log')
        head = '# check: 4 parts, 4 jobs, limit 300 s, started 2026-01-01T10:00:00\n'
        change = '# jobs: %d at a time since 2026-01-01T10:%d:00 (chosen)\n'
        rows = 'EXACT 2022 a.ipt\nEXACT 2022 b.ipt\n'
        left = lambda text: (open(path, 'w').write(head + text), progress.run_state(self.out, now))[1]
        self.assertEqual(left(rows)['left'], 1800)
        self.assertEqual(left(rows + change % (2, 15))['left'], 2700)      # 4 for 15 min, 2 for 15 min; 2 from here on
        s = left(rows + change % (0, 15))
        self.assertEqual((s['left'], s['paused']), (None, True)); self.assertIn('Paused', progress.run_card(s, now))


class Server(Folder):
    def setUp(self):
        super().setUp()
        with open(os.path.join(self.out, 'progress.html'), 'w') as f: f.write('<html><head></head><body>page</body></html>')
        self.server = progress.server(self.out, 0, git=False)
        self.port = self.server.server_address[1]; self.host = '127.0.0.1:%d' % self.port
        threading.Thread(target=self.server.serve_forever, kwargs={'poll_interval': 0.02}, daemon=True).start()
        self.addCleanup(self.server.server_close); self.addCleanup(self.server.shutdown)

    def call(self, method, path, body=None, **headers):
        c = http.client.HTTPConnection('127.0.0.1', self.port, timeout=10)
        c.request(method, path, body, {k.replace('_', '-'): v for k, v in dict({'Host': self.host}, **headers).items() if v is not None})
        r = c.getresponse(); got = r.status, r.read(); c.close()
        return got

    def post(self, body, path='/jobs', **headers):
        return self.call('POST', path, body, **dict({'Origin': 'http://' + self.host, 'X_Jobs_Token': self.server.token, 'Content_Type': 'application/json'}, **headers))[0]

    def test_it_takes_the_wish_and_nothing_else(self):
        control = self.run_of(2); good = json.dumps({'run': control.id, 'jobs': 3})
        wish = os.path.join(self.out, run_control.WISH)
        for code, body, headers in ((403, good, {'X_Jobs_Token': 'x'}), (403, good, {'X_Jobs_Token': None}), (403, good, {'X_Jobs_Token': '\xe9'}), (403, good, {'Host': 'evil.example:%d' % self.port}),
                                    (403, good, {'Host': '127.0.0.1'}), (403, good, {'Origin': 'http://evil.example'}), (403, good, {'Origin': None}), (403, good, {'Origin': 'null'}),
                                    (415, good, {'Content_Type': 'text/plain'}), (413, good + ' ' * 300, {}), (411, good, {'Content_Length': '-5'}), (411, good, {'Transfer_Encoding': 'chunked'}),
                                    (400, '{', {}), (400, '[]', {}), (400, '\xff'.encode('latin-1'), {}), (400, json.dumps({'run': control.id, 'jobs': 7}), {}), (400, json.dumps({'run': control.id, 'jobs': True}), {}),
                                    (400, json.dumps({'run': control.id, 'jobs': 2, 'path': '/x'}), {}), (409, json.dumps({'run': 'old', 'jobs': 2}), {}), (404, good, {'path': '/other'})):
            self.assertEqual(self.post(body, **headers), code, (body[:60], headers))
            self.assertFalse(os.path.exists(wish))
        self.assertEqual(self.post(good), 200)
        until(lambda: control.files.limit == 3)
        with self.assertRaises(OSError): socket.create_connection(('127.0.0.2', self.port), 1)      # this address only

    def test_it_gives_the_page_and_the_state_only(self):
        code, page = self.call('GET', '/'); self.assertEqual(code, 200); self.assertIn(self.server.token.encode(), page)
        self.assertNotIn(self.server.token, open(os.path.join(self.out, 'progress.html')).read())
        code, state = self.call('GET', '/state'); self.assertEqual((code, len(json.loads(state)['runs'])), (200, 2)); self.assertNotIn(self.server.token.encode(), state)
        for path in ('/progress.html', '/run-state.json', '/../progress.html', '/state/', '/?x', '/%2e%2e/'): self.assertEqual(self.call('GET', path)[0], 404, path)
        self.assertEqual(self.call('GET', '/', Host='evil.example')[0], 403)
        self.assertEqual(self.call('PUT', '/jobs')[0], 501)

    def test_killed_while_a_run_goes_the_run_goes_on(self):
        p = subprocess.Popen([sys.executable, os.path.join(ROOT, 'tools', 'progress.py'), '--serve', '--port', '0', '--out', self.out], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
                             env=dict(os.environ, PATH='/nonexistent'))
        self.addCleanup(p.stdout.close)
        line = next(l for l in p.stdout if 'http://' in l); port = int(line.split(':')[-1].split('/')[0])
        control, work = self.run_of(2), Work(0.01)
        with control.pool() as pool:
            t = threading.Thread(target=pool.map, args=(work, list(range(60)), control.files)); t.start()
            socket.create_connection(('127.0.0.1', port), 5).close()
            p.kill(); p.wait(); t.join(20)
        self.assertEqual(sorted(work.done), list(range(60))); self.assertEqual(control.files.limit, 2)


if __name__ == '__main__':
    unittest.main()
