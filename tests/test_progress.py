"""tools/progress.py reads the check log, edits the roadmap and writes the page (no SolidCraft, no git)."""
import contextlib, datetime, io, json, os, re, sys, tempfile, unittest
from unittest import mock
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'tools'))
import progress

RUNS = [
    {'run': 1, 'date': '2026-11-20', 'change': 'first run', 'parts': 10, 'exact': 2, 'differs': 6, 'no_reference': 2},
    {'run': 2, 'date': '2026-11-21', 'time': '19:39', 'change': 'holes & <slots>', 'parts': 20, 'exact': 8, 'within_tolerance': 1,
     'import_only': 3, 'no_solid': 2, 'differs': 4, 'no_reference': 1, 'other': 1, 'plugin': {'history': 9}},
]
ROADMAP = {'milestones': [
    {'title': 'Parts', 'goal': 'every part', 'note': None, 'steps': [
        {'text': 'Holes', 'state': 'done'}, {'text': 'Loft feature', 'state': 'in progress'}]},
    {'title': 'Assemblies', 'goal': 'parts in place', 'note': 'needs <input_folder>', 'steps': [
        {'text': 'Occurrences', 'state': 'not started'}, {'text': 'Joints', 'state': 'not started'}]},
]}
NOW = datetime.datetime(2026, 11, 20, 10, 30)


def setUpModule():
    """What Claude Code keeps is a folder of the tests' own, an empty one: the sessions of this
    machine are never read."""
    home = tempfile.TemporaryDirectory()
    unittest.addModuleCleanup(home.cleanup)
    unittest.addModuleCleanup(setattr, progress.process, 'HOME', progress.process.HOME)
    progress.process.HOME = home.name


class Progress(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); d = self.tmp.name
        self.data, self.roadmap, self.log = (os.path.join(d, n) for n in ('results.json', 'roadmap.json', 'check-run.log'))
        json.dump(RUNS, open(self.data, 'w')); json.dump(ROADMAP, open(self.roadmap, 'w'))
        # Fusion's recorded runs are the test's own: none, so the tile is the one before a first run
        self.fusion_data, progress.record_run.FUSION_DATA = progress.record_run.FUSION_DATA, os.path.join(d, 'results-fusion.json')
        self.addCleanup(setattr, progress.record_run, 'FUSION_DATA', self.fusion_data)
        old = [{'part': 'a/one.ipt', 'result': 'DIFFERS'}, {'part': 'b.ipt', 'result': 'NO REFERENCE', 'file': '/x/b.ipt'}, {'part': 'a/two (2).ipt', 'result': 'EXACT'},
               {'part': 'c.ipt', 'result': 'DIFFERS'}]
        json.dump(old, open(os.path.join(d, 'check-report.prev.json'), 'w'))
        open(self.log, 'w').write('# check: 4 parts, 2 jobs, limit 300 s, started 2026-11-20T10:00:00\n'
                                  'EXACT          2022   a/one.ipt\n'
                                  'WITHIN TOLERANCE 2022   a/two (2).ipt  (area +0.1%)\n'
                                  'TIMEOUT        ?      b.ipt  (no result after 300 s (killed))\n')

    def tearDown(self):
        self.tmp.cleanup()

    def page(self):
        progress.write(self.tmp.name, self.data, self.roadmap, git=False, now=NOW)
        return open(os.path.join(self.tmp.name, 'progress.html')).read()

    def cli(self, *args):
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            progress.main(['--out', self.tmp.name, '--data', self.data, '--roadmap', self.roadmap, *args])
        return err.getvalue()

    def test_log_changes_and_forecast(self):
        total, start, new, finished, kept = progress.read_log(self.log)
        self.assertEqual((total, finished, kept), (4, False, (0, 0)))
        self.assertEqual(new, {'a/one.ipt': 'EXACT', 'a/two (2).ipt': 'WITHIN TOLERANCE', 'b.ipt': 'TIMEOUT'})
        s = progress.run_state(self.tmp.name, NOW)
        self.assertEqual((s['done'], s['gained'], s['lost'], s['before']), (3, 1, 1, 1))
        self.assertAlmostEqual(s['left'], 600)
        self.assertIn('3 of 4 parts (75.0 %), about 10m left', progress.run_text(s))
        open(self.log, 'a').write('DIFFERS        2022   c.ipt  (volume +1%)\n\nreport: out/check-report.html, out/check-report.md\n')
        s = progress.run_state(self.tmp.name, NOW)
        self.assertTrue(s['finished'])
        self.assertIn('exact: 1 before, now 1 of 4', progress.run_text(s))

    def test_a_run_that_was_stopped_shows_as_ended(self):
        """A check without its report whose process is gone was stopped: never 'running', no time left."""
        state = os.path.join(self.tmp.name, progress.run_control.STATE)
        json.dump({'ended': False, 'pid': os.getpid(), 'born': progress.run_control.born(os.getpid())}, open(state, 'w'))
        s = progress.run_state(self.tmp.name, NOW)
        self.assertEqual((s['stopped'], s['finished']), (False, False))       # its process goes
        self.assertIn('check running: 3 of 4 parts', progress.run_text(s))
        json.dump({'ended': False, 'pid': 2 ** 22 + 7, 'born': 1}, open(state, 'w'))
        s = progress.run_state(self.tmp.name, NOW)
        self.assertEqual((s['stopped'], s['finished'], s['left']), (True, True, None))
        text = progress.run_text(s)
        self.assertIn('check stopped before its end: 3 of 4 parts (75.0 %)', text)
        self.assertNotIn('left', text); self.assertNotIn('running', text)
        page = self.page()
        self.assertIn('before its end: 3 of 4 parts', page)
        self.assertNotIn('Inventor check running', page); self.assertNotIn('In progress', page)
        self.assertIsNone(progress.whole_left(progress.states(self.tmp.name, NOW)))
        # a run that ended and wrote its report is finished, whatever its process
        open(self.log, 'a').write('DIFFERS        2022   c.ipt\n\nreport: out/check-report.html, out/check-report.md\n')
        s = progress.run_state(self.tmp.name, NOW)
        self.assertEqual((s['stopped'], s['finished']), (False, True))

    def test_files_kept_for_a_timeout_are_no_work_left(self):
        """The files a run does not start (timed out before) are counted and shown, never as work
        left: the time left is that of the files it starts."""
        open(self.log, 'w').write('# check: 6 parts, 3 kept (timed out before, not started), 2 jobs, limit 300 s, started 2026-11-20T10:00:00\n'
                                  'EXACT          2022   a/one.ipt\n'
                                  'TIMEOUT        ?      b.ipt  (not started: no result within the limit in an earlier run)\n')
        total, start, new, finished, kept = progress.read_log(self.log)
        self.assertEqual((total, len(new), kept), (6, 2, (3, 1)))
        s = progress.run_state(self.tmp.name, NOW)
        self.assertEqual((s['done'], s['total'], s['kept']), (4, 6, 3))     # the three kept are done from the start
        self.assertAlmostEqual(s['left'], 30 * 60 * 2 / 1 * 2 / 2)          # one file started in 30 min of 2 jobs, two to start
        text = progress.run_text(s)
        self.assertIn('  not started (timed out before): 3', text)
        self.assertNotIn('new timeouts', text)                               # the run goes: not known yet
        self.assertIn('not started (timed out before): <b>3</b>', self.page())
        # only kept files so far: no time left to reckon, and none shown
        open(self.log, 'w').write('# check: 6 parts, 3 kept (timed out before, not started), 2 jobs, limit 300 s, started 2026-11-20T10:00:00\n'
                                  'TIMEOUT        ?      b.ipt  (not started: no result within the limit in an earlier run)\n')
        self.assertIsNone(progress.run_state(self.tmp.name, NOW)['left'])
        # finished: the count of its new timeouts, from the run's record
        open(self.log, 'a').write('\nreport: out/check-report.html, out/check-report.md\n')
        self.assertIsNone(progress.run_state(self.tmp.name, NOW)['new_timeouts'])      # a record without the list
        json.dump({'new_timeouts': [{'file': 'x.ipt', 'before': 'EXACT'}, {'file': 'y.ipt', 'route': 'plugin', 'before': 'plugin gave history'}], 'not_started': 3},
                  open(os.path.join(self.tmp.name, 'check-report.run.json'), 'w'))
        s = progress.run_state(self.tmp.name, NOW)
        self.assertEqual((s['new_timeouts'], s['kept'], s['left']), (2, 3, None))
        self.assertIn('  new timeouts: 2', progress.run_text(s))
        self.assertIn('new timeouts: <b>2</b>', self.page())
        json.dump({'new_timeouts': []}, open(os.path.join(self.tmp.name, 'check-report.run.json'), 'w'))
        self.assertIn('  new timeouts: 0', progress.run_text(progress.run_state(self.tmp.name, NOW)))

    def test_page(self):
        text = self.page()
        self.assertIn('70.0 %', text)                          # correct, 14 of 20: the run chart and table
        self.assertIn('<h1>Autodesk import</h1>', text)        # one page for every system
        self.assertIn('Fusion designs', text)                  # no run yet: a tile without a share
        self.assertIn('<h2>Fusion designs (.f3d, .f3z)</h2><p class="big">–</p>', text)
        for tab in ('overview', 'inventor', 'fusion', 'roadmap', 'runs'):      # a tab for each system
            self.assertIn(f'<div class="tab" id="{tab}">', text)
        self.assertNotIn('Shape only', text)                   # the runs did not record the split: nothing invented
        self.assertIn('40.0 % <span class="dim aside">8 parts</span>', text)    # history exact: a fact
        self.assertIn('45.0 %', text)                          # the plugin gives the history
        self.assertIn('holes &amp; &lt;slots&gt;', text)
        self.assertIn('needs &lt;input_folder&gt;', text)
        self.assertIn('Inventor check running: 3 of 4 parts', text)
        self.assertIn('<li class="milestone in-progress">', text)
        self.assertIn('http-equiv="refresh"', text)
        self.assertLess(text.index('<td>2</td>'), text.index('<td>1</td>'))   # newest run first
        self.assertIn('Failed (timeout, error, rebuild failed)', text)     # b.ipt, not linked while the run goes on
        self.assertNotIn('check-report.html#', text)
        self.assertIn('<button class="copy" data-path="/x/b.ipt">Copy path</button>', text)   # copyable all the same
        open(self.log, 'a').write('DIFFERS        2022   c.ipt\n\nreport: out/check-report.html, out/check-report.md\n')
        json.dump([{'part': 'a/one.ipt', 'file': '/x/my parts/a/one.ipt'}], open(os.path.join(self.tmp.name, 'check-report.json'), 'w'))
        text = self.page()
        self.assertIn('<button class="copy" data-path="/x/my parts/a/one.ipt">Copy path</button>', text)
        self.assertIn('<a class="name" href="check-report.html#%s"><span class="dir">a/</span><b>one.ipt</b></a>' % progress.anchor('a/one.ipt'), text)   # became exact
        self.assertIn('exact, now within tolerance', text)                    # worse
        self.assertNotIn('file://', text)
        self.assertEqual(re.findall(r'https?://', text), [])

    def test_roadmap_edits(self):
        self.cli('--step', 'loft', 'done')
        self.cli('--step', 'JOINTS', 'started')
        self.cli('--add-step', 'assem', 'A check for assemblies')
        rm = json.load(open(self.roadmap))
        self.assertEqual([(s['text'], s['state']) for s in rm['milestones'][1]['steps']],
                         [('Occurrences', 'not started'), ('Joints', 'in progress'), ('A check for assemblies', 'not started')])
        self.assertEqual(rm['milestones'][0]['steps'][1]['state'], 'done')
        self.assertEqual(progress.milestone_state(rm['milestones'][0]), 'done')

    def test_done_step_keeps_its_day(self):
        self.cli('--step', 'loft', 'done')
        step = json.load(open(self.roadmap))['milestones'][0]['steps'][1]
        at = datetime.datetime.fromisoformat(step['done'])
        self.assertIsNotNone(at.tzinfo)                                       # a moment, not a day: the page shows it in the reader's zone
        self.assertLess(abs((datetime.datetime.now().astimezone() - at).total_seconds()), 60)
        self.assertIn('<time class="when" datetime="2026-12-05T14:03:00+01:00">', progress.step_day({'done': '2026-12-05T14:03:00+01:00'}))
        self.assertIn('<time class="when day" datetime="2026-12-05">', progress.step_day({'done': '2026-12-05'}))   # only the day is known
        self.assertEqual(progress.step_day({'done': 'soon'}), '')
        self.assertEqual(progress.step_day({'text': 'no day'}), '')
        self.cli('--step', 'loft', 'started')                                  # opened again: the day goes
        self.assertNotIn('done', json.load(open(self.roadmap))['milestones'][0]['steps'][1])

    def test_done_milestone_stays_closed(self):
        self.cli('--step', 'loft', 'done')
        before = open(self.roadmap).read()
        with self.assertRaises(SystemExit):
            self.cli('--add-step', 'parts', 'Sheet metal')
        self.assertEqual(open(self.roadmap).read(), before)

    def test_ambiguous_step_changes_nothing(self):
        before = open(self.roadmap).read()
        for args in (('--step', 'o', 'done'), ('--step', 'nothing like it', 'done'), ('--step', 'holes', 'half'),
                     ('--add-step', 'xyz', 'new')):
            with self.assertRaises(SystemExit):
                self.cli(*args)
        self.assertEqual(open(self.roadmap).read(), before)

    def test_broken_roadmap_keeps_the_page(self):
        open(self.roadmap, 'w').write('{"milestones": [')
        text = self.page()
        self.assertIn('The roadmap cannot be shown', text)
        self.assertIn('70.0 %', text)

    def test_repository_roadmap_loads(self):
        self.assertTrue(progress.load_roadmap()['milestones'])

    def test_edit_draws_the_chart(self):
        self.cli('--step', 'loft', 'done')
        svg = open(os.path.join(self.tmp.name, 'img', 'roadmap.svg')).read()
        self.assertIn('aria-label="Roadmap: 1 Parts: done; 2 Assemblies: next"', svg)
        md = open(os.path.join(self.tmp.name, 'ROADMAP.md')).read()
        self.assertIn('## 2. Assemblies', md)
        self.assertIn('- ⬜ Joints', md)
        self.assertIn('> needs <input_folder>', md)

    def test_readme_block_is_written_between_its_markers(self):
        docs = os.path.join(self.tmp.name, 'repo', 'docs'); os.makedirs(docs)
        roadmap = os.path.join(docs, 'roadmap.json')
        json.dump(dict(ROADMAP, readme_link='All of it: [here]{link}.'), open(roadmap, 'w'))
        readme = os.path.join(self.tmp.name, 'repo', 'README.md')
        open(readme, 'w').write('# x\n\n<!-- roadmap: generated -->\nold\n<!-- /roadmap -->\n\n## After\n')
        with contextlib.redirect_stdout(io.StringIO()):
            progress.main(['--out', self.tmp.name, '--data', self.data, '--roadmap', roadmap, '--roadmap-chart'])
        text = open(readme).read()
        self.assertNotIn('old', text)
        self.assertIn('alt="Roadmap: 1 Parts: 1 of 2 steps; 2 Assemblies: next"', text)
        self.assertIn('All of it: [here](docs/ROADMAP.md).\n<!-- /roadmap -->\n\n## After\n', text)
        self.assertTrue(os.path.exists(os.path.join(docs, 'ROADMAP.md')) and os.path.exists(os.path.join(docs, 'img', 'roadmap.svg')))

    def test_repository_views_follow_the_roadmap(self):
        views = progress.roadmap_views(progress.load_roadmap(), progress.ROADMAP)
        self.assertEqual(len(views), 3)                                    # picture, detailed page, README
        for path, text in views.items():
            with open(path, encoding='utf-8') as f:
                self.assertEqual(f.read(), text, f'{path} is not drawn from docs/roadmap.json: python3 tools/progress.py --roadmap-chart')


ASSEMBLY_BLOCK = {'assemblies': 8, 'exact': 4, 'incomplete': 2, 'differs': 0, 'no_reference': 1, 'timeout': 1, 'error': 0,
                  'occurrences': {'read': 90, 'placed': 70, 'suppressed': 2, 'left_out': 18, 'left_out_by_reason': {'part-not-found': 18}},
                  'bodies': {'expected': 70, 'measured': 50, 'placement_only': 20, 'not_compared': 0},
                  'constraints': {'read': 10, 'written': 6, 'refused': 1, 'not_imported': 3}, 'plugin': {'exact': 3}}


class Kinds(unittest.TestCase):
    """Parts and assemblies apart: progress and forecast per kind, the last run's numbers and the
    history of each; runs without assemblies stay as they were."""
    setUp, tearDown, page = Progress.setUp, Progress.tearDown, Progress.page

    def test_runs_show_the_time_they_were_recorded(self):
        html = progress.runs_card(RUNS)
        self.assertIn('<td>11-21 <span class="dim">19:39</span></td>', html)
        self.assertIn('<td>11-20</td>', html)            # an old run without a time: the date alone

    def test_fusion_log_and_tile(self):
        folder = os.path.join(self.tmp.name, 'fusion')
        os.makedirs(folder)
        open(os.path.join(folder, 'check-fusion.log'), 'w').write(
            '# fusion check: 4 files, 6 jobs, limit 300 s, started 2026-11-20T11:50:00\n'
            'SOLIDS        a.f3d\nNO SOLID      b.f3z!1.f3d\nNO REFERENCE  b.f3z!2.f3d  (SolidCraft turns faces of the stored solid over)\n')
        s = progress.fusion_state(self.tmp.name, NOW)
        self.assertEqual((s['files'], s['done'], s['total'], s['finished']), ((4, 2), 3, 6, False))      # 3 designs in 2 of 4 files: 6 to expect
        self.assertEqual(dict(s['counts']), {'SOLIDS': 1, 'NO SOLID': 1, 'NO REFERENCE': 1})
        self.assertIn('Fusion check running: 3 of 6 designs', progress.fusion_text(s))
        with open(os.path.join(folder, 'check-fusion.log'), 'a') as f: f.write('# designs: 9\n')      # the run knows its designs once the archives are unpacked
        self.assertEqual(progress.fusion_state(self.tmp.name, NOW)['total'], 9)
        self.assertIn('Fusion check running: 3 of 9 designs (.f3d, .f3z)', self.page())
        json.dump([{'run': 1, 'date': '2026-11-20', 'commit': 'abc', 'change': 'first', 'designs': 4, 'files': 3, 'solids': 3, 'no_solid': 1, 'bodies': 7}],
                  open(progress.record_run.FUSION_DATA, 'w'))
        text = self.page()
        self.assertIn('<h2>Fusion designs (.f3d, .f3z)</h2><p class="big">75.0 %</p><p class="what">all solids read: 3 of 4 designs</p>', text)
        self.assertIn('<h2>Fusion designs (.f3d, .f3z) by run</h2>', text)
        self.assertIn('<h2>Fusion files (.f3d, .f3z)</h2><p class="big">–</p><p class="what">not opened by a recorded run yet', text)
        # the second stage: the files written as designs and opened, live and recorded
        with open(os.path.join(folder, 'check-fusion.log'), 'a') as f:
            f.write('# opened as designs: 2 files\nopened: DESIGN EXACT a.f3d\nopened: DESIGN INCOMPLETE b.f3z  (2 left out: body-not-read)\n')
        s = progress.fusion_state(self.tmp.name, NOW)
        self.assertEqual((s['finished'], s['opened']['done'], s['opened']['total'], dict(s['opened']['counts'])),
                         (True, 2, 2, {'DESIGN EXACT': 1, 'DESIGN INCOMPLETE': 1}))
        self.assertIn('opened as designs: 2 of 2 files (running): design exact 1, design incomplete 1', progress.fusion_text(s))
        self.assertIn('Fusion check running: 2 of 2 files opened as designs', self.page())
        run = {'run': 2, 'date': '2026-11-21', 'commit': 'abc', 'change': 'opened', 'designs': 4, 'files': 3, 'solids': 3, 'no_solid': 1, 'bodies': 7,
               'opened': {'files': 3, 'exact': 2, 'incomplete': 1, 'bodies': {'distinct': 6, 'places': 7}, 'occurrences': {'read': 5, 'placed': 5}}}
        json.dump([run], open(progress.record_run.FUSION_DATA, 'w'))
        text = self.page()
        # two tiles, as Inventor's: the files that open correctly, the designs with all their solids
        self.assertIn('<h2>Fusion files (.f3d, .f3z)</h2><p class="big">–</p><p class="what">fully imported: not counted by a recorded run yet</p>', text)
        self.assertIn('<h2>Fusion designs (.f3d, .f3z)</h2><p class="big">75.0 %</p><p class="what">all solids read: 3 of 4 designs</p>', text)
        self.assertIn('<dt>Bodies in the designs</dt><dd>6 <span class="dim">in 7 places</span></dd>', text)
        self.assertNotIn('Fusion files opened as designs</h2>', text)
        self.assertNotIn('Plugin correct</dt>', text)
        self.assertNotIn('With history</dt>', text)             # nor of the histories no run counted             # no run measured the plugin: nothing said of it
        self.assertNotIn('Not in the plugin yet', text)
        # the third stage: each file through the installed plugin, live and recorded, counted apart
        self.assertNotIn('plugin', s)
        with open(os.path.join(folder, 'check-fusion.log'), 'a') as f:
            f.write('# through the plugin: /x/autodesk-import.zip installed in /x/plugins\nplugin: PLUGIN EXACT      a.f3d\n'
                    'plugin: REFUSED           b.f3z  (b.f3z cannot be read as a Fusion design)\n')
        s = progress.fusion_state(self.tmp.name, NOW)
        self.assertEqual((s['plugin']['done'], s['plugin']['total'], dict(s['plugin']['counts'])), (2, 2, {'PLUGIN EXACT': 1, 'REFUSED': 1}))
        self.assertEqual(dict(s['opened']['counts']), {'DESIGN EXACT': 1, 'DESIGN INCOMPLETE': 1})
        self.assertIn('through the plugin: 2 of 2 files (running): plugin exact 1, refused 1', progress.fusion_text(s))
        self.assertIn('Fusion check running: 2 of 2 files through the plugin', self.page())
        json.dump([run, dict(run, run=3, plugin={'files': 3, 'exact': 1, 'incomplete': 1, 'refused': 1},
                              history={'whole': 1, 'partly': 1, 'components': 9, 'kept': 4})], open(progress.record_run.FUSION_DATA, 'w'))
        text = self.page()
        self.assertIn('<dt>With history</dt><dd>66.7 % <span class="dim aside">2 files, 1 of them whole</span></dd>', text)
        self.assertIn('<dt>Plugin correct</dt><dd>33.3 % <span class="dim aside">1 of 3 files</span></dd>', text)
        self.assertIn('<th>Correct</th><th>History</th><th>Plugin correct</th><th>Solids read</th>', text)
        self.assertIn('<td class="up">66.7 %</td><td>66.7 %</td><td>33.3 %</td><td>75.0 %</td>', text)      # run 3: correct, history, plugin, solids
        self.assertIn('<td class="up">66.7 %</td><td>–</td><td>–</td><td>75.0 %</td>', text)      # run 2: no histories counted, no plugin stage
        self.assertIn('<circle cx="90.00%" cy="', text)             # the runs have a chart, as Inventor's
        self.assertIn('class="plugin"><title>run 3: plugin correct 33.3 %</title>', text)
        self.assertNotIn('run 2: plugin correct', text)               # a run without the stage leaves a gap
        with mock.patch.object(progress.record_run, 'fusion_release', return_value=False):
            self.assertIn('exactly those solids; in the plugin from the next release', self.page())
        with mock.patch.object(progress.record_run, 'fusion_release', return_value='v0.3.0'):
            self.assertIn('exactly those solids; in the plugin since v0.3.0', self.page())

    def test_page_without_an_assembly_run(self):
        text = self.page()
        self.assertIn('No run has measured the assemblies yet', text)
        self.assertNotIn('exact, every part in place', text)
        self.assertIn('<h2>Inventor parts (.ipt)</h2><p class="big">–</p><p class="what">fully imported: not counted by a recorded run yet</p>', text)

    def test_the_headline_is_the_readmes_split(self):
        split = {'history': 9, 'import_only': 3, 'exact_body': 4}
        runs = [RUNS[0], dict(RUNS[1], plugin=split), dict(RUNS[1], run=3, assemblies=ASSEMBLY_BLOCK)]
        tile = progress.headline(runs[:2])
        self.assertIn('<p class="big">66.7 %</p><p class="what">fully imported: 12 of 18 parts that hold a solid</p>', tile)
        self.assertIn('<dt>Shape only</dt><dd>22.2 % <span class="dim aside">4 parts</span></dd>', tile)
        self.assertIn('<dt>Not yet</dt><dd>11.1 % <span class="dim aside">2 parts</span></dd>', tile)
        self.assertIn('parts that hold a solid, run 2</p>', progress.headline(runs))      # a later run without it: the last one that has it, named
        self.assertNotIn('ully imported', progress.assemblies_headline(runs))             # the assemblies keep theirs until a run records a split
        runs[2]['assemblies'] = dict(ASSEMBLY_BLOCK, imported={'full': 1, 'shape': 2, 'not_yet': 1})
        self.assertIn('<p class="big">25.0 %</p><p class="what">fully imported: 1 of 4 assemblies that hold a solid</p>', progress.assemblies_headline(runs))
        json.dump([{'run': 1, 'date': '2026-11-20', 'commit': 'abc', 'change': 'first', 'designs': 9, 'files': 9, 'solids': 9, 'bodies': 9,
                    'opened': {'files': 9, 'exact': 7, 'bodies': {'distinct': 6, 'places': 7}, 'occurrences': {'read': 5, 'placed': 5}},
                    'plugin': {'files': 9, 'no_solid': 1, 'exact': 7, 'exact_by_history': {'whole': 1, 'no_history': 1, 'partly': 2, 'solids': 3}}}],
                  open(progress.record_run.FUSION_DATA, 'w'))
        tile = progress.fusion_headline(ROADMAP)
        self.assertIn('<p class="big">25.0 %</p><p class="what">fully imported: 2 of 8 files that hold a solid</p>', tile)
        self.assertIn('<dt>Shape only</dt><dd>62.5 %', tile)

    def test_a_first_check_in_a_folder_of_its_own(self):
        os.remove(os.path.join(self.tmp.name, 'check-report.prev.json'))      # no run before to compare with
        self.assertIn('Inventor check running: 3 of 4 parts', self.page())

    def test_a_run_with_assemblies(self):
        json.dump(RUNS + [dict(RUNS[1], run=3, date='2026-11-22', change='assemblies too', assemblies=ASSEMBLY_BLOCK)], open(self.data, 'w'))
        # the parts' log announces 4 assemblies after them; the last assemblies' check took 100 s for 8
        lines = open(self.log).read().splitlines(True)
        lines[0] = lines[0].replace('4 parts,', '4 parts (then 4 assemblies),')
        open(self.log, 'w').write(''.join(lines))
        json.dump({'seconds': 100, 'assemblies': 8}, open(os.path.join(self.tmp.name, 'check-assemblies.run.json'), 'w'))
        open(os.path.join(self.tmp.name, 'check-assemblies.log'), 'w').write(
            '# assemblies: 8, 8 jobs, limit 300 s, started 2026-11-19T09:00:00\nASSEMBLY EXACT          3 s  old.iam\n\nreport: x\n')
        got = progress.states(self.tmp.name, NOW)
        self.assertTrue(got['assemblies']['waiting'])                 # the log of the check before is not this run's
        self.assertAlmostEqual(got['assemblies']['left'], 50)
        self.assertAlmostEqual(progress.whole_left(got), 650)        # 600 s of parts, then the assemblies
        text = progress.runs_text(got)
        self.assertIn('Assemblies (.iam): 4 to check after the parts, about 1m', text)
        self.assertIn('whole run: about 11m left', text)
        page = self.page()
        self.assertIn('Assemblies (.iam): 4 to check after the parts', page)
        self.assertIn('the whole run (every kind): about 11m left', page)
        self.assertIn('exact, every part in place: 4 of 8 assemblies', page)
        self.assertIn('<td class="up">50.0 %</td><td>25.0 %</td><td>70 of 90</td><td>37.5 %</td>', page)   # the assemblies' history
        # the parts are done, the assemblies run: their own count and forecast, against their run before
        open(self.log, 'a').write('DIFFERS        2022   c.ipt\n\nreport: out/check-report.html, out/check-report.md\n')
        json.dump([{'assembly': 'x/a.iam', 'file': '/x/a.iam', 'result': 'ASSEMBLY INCOMPLETE'}, {'assembly': 'b.iam', 'result': 'ASSEMBLY EXACT'},
                   {'assembly': 'c.iam', 'result': 'ASSEMBLY EXACT'}, {'assembly': 'd.iam', 'result': 'NO REFERENCE'}],
                  open(os.path.join(self.tmp.name, 'check-assemblies.prev.json'), 'w'))
        open(os.path.join(self.tmp.name, 'check-assemblies.log'), 'w').write(
            '# assemblies: 4, 8 jobs, limit 300 s, started 2026-11-20T10:20:00\n'
            'ASSEMBLY EXACT          3 s  x/a.iam\nTIMEOUT               300 s  b.iam  (no result within 300 s)\n')
        got = progress.states(self.tmp.name, NOW)
        a = got['assemblies']
        self.assertEqual((a['done'], a['total'], a['gained'], a['lost'], a['before'], a['forecast']), (2, 4, 1, 1, 2, 2))
        self.assertAlmostEqual(a['left'], 600)
        self.assertIn('Assemblies (.iam) check running: 2 of 4 assemblies (50.0 %)', progress.run_text(a))
        self.assertIn('assembly exact: 2 before, forecast 2 of 4', progress.run_text(a))
        page = self.page()
        self.assertIn('Inventor check running: 2 of 4 assemblies', page)
        self.assertIn('Assemblies (.iam) to look at', page)
        self.assertIn('<button class="copy" data-path="/x/a.iam">Copy path</button>', page)
        self.assertIn('assembly incomplete, now assembly exact', page)

    def test_a_pass_over_the_assemblies_that_ended_is_not_in_progress(self):
        """The owner's case: a pass that was stopped after 8 of 51 assemblies showed 'IN PROGRESS,
        3h48m left' for good. With the assemblies kept for a timeout: nothing running, nothing left."""
        lines = open(self.log).read().splitlines(True)
        lines[0] = lines[0].replace('4 parts,', '4 parts (then 51 assemblies),')
        open(self.log, 'w').write(''.join(lines) + 'DIFFERS        2022   c.ipt\n\nreport: out/check-report.html, out/check-report.md\n')
        log = os.path.join(self.tmp.name, 'check-assemblies.log')
        head = '# assemblies: 51, %s2 jobs, limit 300 s, started 2026-11-20T10:20:00\n'
        rows = ''.join('TIMEOUT               300 s  t%d.iam  (no result within 300 s)\n' % i for i in range(8))
        state = os.path.join(self.tmp.name, progress.run_control.STATE)
        open(log, 'w').write(head % '' + rows)
        json.dump({'ended': False, 'pid': 2 ** 22 + 7, 'born': 1}, open(state, 'w'))      # its process is gone
        a = progress.states(self.tmp.name, NOW)['assemblies']
        self.assertEqual((a['done'], a['total'], a['stopped'], a['finished'], a['left']), (8, 51, True, True, None))
        self.assertIn('Assemblies (.iam) check stopped before its end: 8 of 51 assemblies', progress.run_text(a))
        page = self.page()
        self.assertIn('before its end: 8 of 51 assemblies', page)
        self.assertNotIn('In progress', page); self.assertNotIn('check running', page); self.assertNotIn(' left</span>', page)
        self.assertIsNone(progress.whole_left(progress.states(self.tmp.name, NOW)))
        # the next run does not start the 43 it kept: 8 files are its work, and they are done
        kept = ''.join('TIMEOUT                 0 s  k%d.iam  (not started: no result within the limit in an earlier run)\n' % i for i in range(43))
        open(log, 'w').write(head % '43 kept (timed out before, not started), ' + kept + rows.replace('TIMEOUT               300 s', 'ASSEMBLY EXACT          3 s')
                             + '\nreport: x\n')
        json.dump({'ended': True, 'pid': os.getpid(), 'born': None}, open(state, 'w'))
        json.dump({'new_timeouts': [], 'not_started': 43}, open(os.path.join(self.tmp.name, 'check-assemblies.run.json'), 'w'))
        a = progress.states(self.tmp.name, NOW)['assemblies']
        self.assertEqual((a['done'], a['total'], a['kept'], a['stopped'], a['finished'], a['new_timeouts']), (51, 51, 43, False, True, 0))
        text = progress.run_text(a)
        self.assertIn('check finished: 51 of 51 assemblies', text)
        self.assertIn('  not started (timed out before): 43', text); self.assertIn('  new timeouts: 0', text)
        # while it goes, with 4 of the 8 done: the time left is that of the other 4
        open(log, 'w').write(head % '43 kept (timed out before, not started), ' + kept[:len(kept) // 43 * 10] + rows.replace('TIMEOUT               300 s', 'ASSEMBLY EXACT          3 s')[:len(rows) // 8 * 4])
        json.dump({'ended': False, 'pid': os.getpid(), 'born': progress.run_control.born(os.getpid())}, open(state, 'w'))
        a = progress.states(self.tmp.name, NOW)['assemblies']
        self.assertEqual((a['done'], a['total'], a['kept'], a['finished']), (47, 51, 43, False))
        self.assertAlmostEqual(a['left'], 10 * 60 * 2 / 4 * 4 / 2)           # 4 started in 10 min of 2 jobs, 4 to start
        self.assertIn('not started (timed out before): <b>43</b>', self.page())

    def test_a_fusion_check_with_kept_files_and_one_that_was_stopped(self):
        folder = os.path.join(self.tmp.name, 'fusion'); os.makedirs(folder)
        log = os.path.join(folder, 'check-fusion.log')
        text = ('# fusion check: 3 files, 1 jobs, limit 300 s, started 2026-11-20T10:00:00\n# designs: 3 (1 kept: timed out before, not started)\n'
                'SOLIDS        a.f3d\nTIMEOUT       b.f3d  (not started: no result within the limit in an earlier run)\nSOLIDS        c.f3d\n'
                '# opened as designs: 3 files (2 kept: timed out before, not started)\nopened: DESIGN EXACT a.f3d\n'
                'opened: TIMEOUT      b.f3d  (not started: no result within the limit in an earlier run)\n')
        open(log, 'w').write(text)
        state = os.path.join(folder, progress.run_control.STATE)
        json.dump({'ended': False, 'pid': 2 ** 22 + 7, 'born': 1}, open(state, 'w'))
        s = progress.fusion_state(self.tmp.name, NOW)
        self.assertEqual((s['stopped'], s['kept'], s['opened']['kept'], s['opened']['done'], s['opened']['total']), (True, 1, 2, 3, 3))
        said = progress.fusion_text(s)
        self.assertIn('Fusion check stopped before its end', said)
        self.assertIn('designs not started (timed out before): 1', said); self.assertIn('opened as designs not started (timed out before): 2', said)
        self.assertNotIn('running', said); self.assertNotIn('left', said)
        page = self.page()
        self.assertNotIn('Fusion check running', page); self.assertIn('Last Fusion check stopped', page)
        # finished: each stage's new timeouts from the record
        open(log, 'a').write('opened: DESIGN EXACT c.f3d\n\nreport: x\n')
        json.dump({'rows': [], 'new_timeouts': [{'file': 'c.f3d', 'route': 'opened', 'before': 'DESIGN EXACT'}], 'not_started': {'solids': 1, 'opened': 2}},
                  open(os.path.join(folder, 'check-fusion.json'), 'w'))
        s = progress.fusion_state(self.tmp.name, NOW)
        self.assertEqual((s['stopped'], s['finished'], s['new_timeouts'], s['opened']['new_timeouts']), (False, True, 0, 1))
        self.assertIn('opened as designs new timeouts: 1', progress.fusion_text(s))

    # the open issues on the overview: GitHub's answer is a stub, kept in issues.json of the test's folder
    ISSUES = [{'number': 5, 'title': 'Loft <b>fails</b> & "more"', 'url': 'https://github.com/o/r/issues/5', 'author': {'login': 'ann<i>'},
               'createdAt': '2026-11-18T09:30:00Z', 'updatedAt': '2026-11-19T09:30:00Z', 'comments': [{}, {}], 'labels': [{'name': 'bug<'}]},
              {'number': 6, 'title': 'Elsewhere', 'url': 'javascript:alert(1)', 'author': None, 'createdAt': None, 'comments': 1, 'labels': None}]

    def shown(self, fetch, minutes=0):
        now = NOW + datetime.timedelta(minutes=minutes)
        progress.write(self.tmp.name, self.data, self.roadmap, git=False, now=now, issues=fetch)
        text = open(os.path.join(self.tmp.name, 'progress.html')).read()
        return text[text.index('<div class="tab" id="overview">'):text.index('<div class="system ')]     # above the systems

    def test_shown_and_escaped(self):
        text = self.shown(lambda: self.ISSUES)
        self.assertIn('<section class="issues"><header><h2>2 open issues</h2>', text)
        self.assertIn('<a href="https://github.com/o/r/issues/5" target="_blank" rel="noopener noreferrer">Loft &lt;b&gt;fails&lt;/b&gt; &amp; &quot;more&quot;</a>', text)
        self.assertIn('<span class="tag">bug&lt;</span>', text)
        self.assertRegex(text, r'ann&lt;i&gt;</span><span class="aside">2d ago</span><span class="aside">2 comments')
        self.assertIn('<b>#6</b><span class="msg">Elsewhere</span><span class="dim"><span class="aside">1 comment</span></span>', text)     # not GitHub's address: no link
        self.assertNotIn('javascript', text)
        self.assertNotIn('<b>fails', text)
        with contextlib.redirect_stdout(io.StringIO()) as out, mock.patch.object(progress, 'gh_issues', lambda: self.fail('asked again')), \
                mock.patch.object(progress, 'last_commits', lambda: []), mock.patch.object(progress.datetime, 'datetime', mock.Mock(wraps=datetime.datetime, now=lambda: NOW)):
            progress.main(['--out', self.tmp.name, '--data', self.data, '--roadmap', self.roadmap])
        self.assertIn('open issues: 2 (#5 Loft <b>fails</b> & "more", #6 Elsewhere)\n', out.getvalue())

    def test_none(self):
        text = self.shown(lambda: [])
        self.assertIn('<p class="dim reports issues-line">No open issues</p>', text)
        self.assertNotIn('<section class="issues">', text)
        self.assertEqual(progress.issues_text(progress.open_issues(self.tmp.name, NOW, None)), 'open issues: 0')
        self.assertNotIn('issues', self.page().split('<div class="system ')[0].split('id="overview">')[1])    # nothing asked: nothing shown

    def test_cache_and_failure(self):
        asked = []
        def fetch(answer):
            return lambda: (asked.append(1), answer)[1]
        self.assertIn('could not be read from GitHub', self.shown(fetch(None)))        # no answer and nothing kept
        self.assertIn('could not be read', progress.issues_text(progress.open_issues(self.tmp.name, NOW, None)))
        self.shown(fetch(self.ISSUES))                                                     # a failure is not asked again within the minute
        self.assertEqual(len(asked), 1)
        self.assertIn('2 open issues', self.shown(fetch(self.ISSUES), 2))
        self.assertIn('2 open issues', self.shown(fetch([]), 2.5))                    # fresh: the kept answer
        self.assertEqual(len(asked), 2)
        text = self.shown(fetch(None), 4)                                             # GitHub fails: the kept list
        self.assertIn('2 open issues', text)
        self.assertNotIn('could not be asked', text)
        text = self.shown(fetch(None), 20)                                            # and its age once it is old
        self.assertIn('2 open issues</h2><span class="dim">as of 18m ago, GitHub could not be asked</span>', text)
        self.assertEqual(len(asked), 4)
        def broken(): raise RuntimeError('gh')
        self.assertIn('2 open issues', self.shown(broken, 30))                        # nothing escapes
        open(os.path.join(self.tmp.name, 'issues.json'), 'w').write('{"fetched": "x"')
        self.assertIn('No open issues', self.shown(fetch([]), 31))                    # a broken file is asked again

    def test_gh(self):
        ok = mock.Mock(returncode=0, stdout=json.dumps(self.ISSUES))
        with mock.patch.object(progress.subprocess, 'run', return_value=ok) as run:
            self.assertEqual(progress.gh_issues(), self.ISSUES)
        self.assertEqual(run.call_args[0][0][:3], ['gh', 'issue', 'list'])
        self.assertEqual(run.call_args[1]['timeout'], 10)
        for bad in (mock.Mock(returncode=1, stdout=''), mock.Mock(returncode=0, stdout='not json')):
            with mock.patch.object(progress.subprocess, 'run', return_value=bad):
                self.assertIsNone(progress.gh_issues())
        for x in (FileNotFoundError('gh'), progress.subprocess.TimeoutExpired('gh', 10)):
            with mock.patch.object(progress.subprocess, 'run', side_effect=x):
                self.assertIsNone(progress.gh_issues())


at = lambda hour, minute=0, day=20: datetime.datetime(2026, 11, day, hour, minute)
# what tools/process.py gives: two sessions at work, one idle with a question, an agent that writes and one that is silent
WORK = {'sessions': [{'id': 'aaaaaaaa-1', 'name': 'a side <task>', 'state': 'idle', 'since': at(9, 28), 'at': at(9, 27), 'ended': True, 'model': 'claude-fable-5-2',
                      'said': 'Shall I take **B**, the `second`? ' + 'x' * 300, 'said_at': at(9, 27), 'notice': ''},
                     {'id': 'bbbbbbbb-2', 'name': 'the loop', 'state': 'busy', 'since': at(10), 'at': at(10, 12), 'ended': True, 'model': 'claude-opus-5-6',
                      'said': 'The run goes on.', 'said_at': at(10, 12), 'notice': ''},
                     {'id': 'cccccccc-3', 'name': '', 'state': 'busy', 'since': at(10, 20), 'at': at(10, 29), 'ended': False, 'model': '', 'said': '', 'said_at': None, 'notice': ''}],
        'agents': [{'task': 'Decode <cones>', 'model': 'claude-fable-5-2', 'named': True, 'began': at(10, 5), 'at': at(10, 29), 'silent': False},
                   {'task': 'Add holes', 'model': 'claude-opus-5-6', 'named': False, 'began': at(22, 40, 19), 'at': at(9, 50), 'silent': True}],
        'lately': [1800.0, 9000.0, 3600.0, 600.0], 'last': at(10, 29)}
STATUS = """# Status

## Waiting for the owner

Kept current at all times.

- **Move to SolidCraft 0.69.1 <now>?** Example: `0.69.1` is out. Recommended: after
  the branches are measured.
- Take the second draw of the sample. It can be undone;
it was taken.

  A second paragraph of the item.
* [The report](https://example.org/x) needs your word!

Not an item.
And its second line.

## Where it stands

- not a question
"""
TEXT = """at work:
  the loop (opus-5-6): waits for its background work since 10:12
  cccccccc (model not known): in a turn, last wrote 10:29
  a side <task> (fable-5-2): idle since 09:28
  agent "Decode <cones>" (fable-5-2): since 10:05 (25m), last wrote 10:29
  agent "Add holes" (opus-5-6, model not named): since 19 Nov 22:40 (11h50m), silent for 40m
next:
  Parts: Loft feature
  then: Assemblies: Occurrences
  the last 4 tasks took 10m to 2h30m, half of them 30m or less
waiting for you:
  Move to SolidCraft 0.69.1 <now>?
  Take the second draw of the sample.
  The report needs your word!"""


class Now(unittest.TestCase):
    """The card at the top of the overview and its lines on the terminal: who works, what is next,
    what waits for the owner."""
    setUp, tearDown = Progress.setUp, Progress.tearDown

    def status(self, text=STATUS):
        path = progress.status_file(self.roadmap)
        open(path, 'w').write(text)
        return path

    def card(self, work=None):
        progress.write(self.tmp.name, self.data, self.roadmap, git=False, now=NOW, work=None if work is None else lambda now: work)
        text = open(os.path.join(self.tmp.name, 'progress.html')).read()
        self.assertLess(text.index('<section class="now"'), text.index('Running now'))                     # on top
        return text[text.index('<section class="now"'):text.index('</section>', text.index('<section class="now"'))]

    def test_what_waits_for_the_owner(self):
        self.assertIsNone(progress.waiting(progress.status_file(self.roadmap)))                           # no file
        self.assertEqual(progress.waiting(self.status()), [
            ('Move to SolidCraft 0.69.1 <now>?', 'Example: 0.69.1 is out. Recommended: after the branches are measured.'),
            ('Take the second draw of the sample.', 'It can be undone; it was taken. A second paragraph of the item.'),
            ('The report needs your word!', '')])
        self.assertEqual(progress.waiting(self.status('## Waiting for the owner\n\nNothing.\n\n## Now\n\n- an item of another section\n')), [])
        self.assertIsNone(progress.waiting(self.status('## Now\n\n- an item\n')))                         # no such heading
        self.assertEqual(progress.waiting(self.status('### waiting for the owner ###\n- no end of a sentence\n-and its next line\n')), [('no end of a sentence -and its next line', '')])

    def test_card(self):
        self.status()
        text = self.card(WORK)
        self.assertIn('<h3>At work <span class=dim>as of 10:30</span></h3>', text)
        rows = re.findall(r'<li.*?</li>', text[:text.index('<h3>Next')])
        self.assertEqual(rows, [
            '<li><span class="tag">session</span> <b>the loop</b> <span class="dim">opus-5-6</span><p class="">waits for its background work since 10:12</p><p class=dim>The run goes on.</p></li>',
            '<li><span class="tag">session</span> <b>cccccccc</b> <span class="dim">model not known</span><p class="">in a turn, last wrote 10:29</p></li>',
            '<li><span class="tag">session</span> <b>a side &lt;task&gt;</b> <span class="dim">fable-5-2</span><p class="">idle since 09:28</p><p class=dim>Shall I take B, the second? %s…</p></li>' % ('x' * 172),
            '<li><span class="tag">agent</span> <b>Decode &lt;cones&gt;</b> <span class="dim">fable-5-2</span><p class="">since 10:05 (25m), last wrote 10:29</p></li>',
            '<li><span class="tag">agent</span> <b>Add holes</b> <span class="dim">opus-5-6</span> <span class=late>model not named</span><p class="late">since 19 Nov 22:40 (11h50m), silent for 40m</p></li>'])
        self.assertEqual(re.findall(r'<li.*?</li>', text[text.index('<h3>Next'):text.index('<h3>Waiting')]), [
            '<li><span class="dim">Parts</span> Loft feature</li>',
            '<li><span class="tag">then</span> <span class="dim">Assemblies</span> Occurrences</li>',
            '<li class="dim">Inventor check: 3 of 4 parts, about 10m left</li>',
            '<li class="dim">the last 4 tasks took 10m to 2h30m, half of them 30m or less</li>'])
        self.assertIn('<div class="asked"><h3>Waiting for you <span class=dim>3</span></h3><ul><li><b>Move to SolidCraft 0.69.1 &lt;now&gt;?</b>'
                      '<p class=dim>Example: 0.69.1 is out. Recommended: after the branches are measured.</p></li>', text)
        self.assertIn('<li><b>The report needs your word!</b></li>', text)
        self.assertNotIn('Nothing', text); self.assertNotIn('example.org', text)
        self.assertRegex(text, r'^<section class="now" data-written="\d{10}">')                              # an open page says when nothing writes it any more
        self.assertIn('<p class="old" hidden>Written 10:30, and nothing has written this page since', text)
        self.assertIn("dataset.written>180)s.querySelector('.old').hidden=false", open(os.path.join(self.tmp.name, 'progress.html')).read())
        self.assertEqual(progress.now_text(WORK, ROADMAP, progress.waiting(progress.status_file(self.roadmap)), NOW), TEXT)

    def test_nothing_at_work(self):
        limit = dict(WORK['sessions'][1], notice="You've hit your Fable limit · resets Dec 20", said='Both agents work.')
        still = dict(WORK, agents=[], sessions=[WORK['sessions'][0], limit])
        text = self.card(still)
        self.assertIn('<ul><li class="down"><b>Nothing is at work, the last entry is of 10:29.</b></li>', text)
        self.assertIn('<b>the loop</b> <span class="dim">opus-5-6</span><p class="down">stopped at a model limit since 10:12</p><p class=dim>Both agents work.</p>', text)
        self.assertIn('<div class=""><h3>Waiting for you</h3><ul><li class="dim">STATUS.md has no list "Waiting for the owner".</li>', text)
        said = progress.now_text(still, ROADMAP, [], NOW).splitlines()
        self.assertEqual((said[0], said[1], said[-1]), ('at work: nothing is at work, the last entry is of 10:29', '  the loop (opus-5-6): stopped at a model limit since 10:12', 'waiting for you: nothing'))
        self.status('## Waiting for the owner\n')
        self.assertIn('<div class=""><h3>Waiting for you</h3><ul><li class="dim">Nothing waits for you.</li>', self.card(still))
        for work in (dict(still, sessions=[WORK['sessions'][2]]), dict(still, agents=WORK['agents'][:1])):      # a session in its turn, an agent
            self.assertNotIn('Nothing is at work', self.card(work))
        unknown = self.card(dict(still, sessions=None))                                                    # who is open is not known: no word on it
        self.assertNotIn('Nothing is at work', unknown); self.assertIn('<li class="dim">Which sessions are open could not be read.</li>', unknown)

    def test_what_cannot_be_read(self):
        self.assertNotIn('At work', self.card())                                                           # nobody was asked
        text = self.card({})
        self.assertIn('<h3>At work <span class=dim>as of 10:30</span></h3><ul><li class="dim">What Claude Code keeps of this project\'s sessions could not be read.</li></ul>', text)
        self.assertIn('<li><span class="dim">Parts</span> Loft feature</li>', text)
        self.assertEqual(progress.now_text({}, ROADMAP, None, NOW), 'next:\n  Parts: Loft feature\n  then: Assemblies: Occurrences\nwaiting for you: STATUS.md has no list "Waiting for the owner"')
        open(self.roadmap, 'w').write('{"milestones": [')
        self.assertIn('<h3>Next</h3><ul><li class="dim">The roadmap could not be read.</li>', self.card({}))
        self.assertEqual(progress.now_text(None, progress.RoadmapError('x'), [], NOW), 'next: the roadmap could not be read\nwaiting for you: nothing')
        done = {'milestones': [{'title': 'Parts', 'steps': [{'text': 'Holes', 'state': 'done'}]}]}
        self.assertEqual(progress.now_text(None, done, [], NOW).splitlines()[0], 'next: no step of the roadmap is open')
        json.dump(done, open(self.roadmap, 'w'))
        self.assertIn('<h3>Next</h3><ul><li class="dim">No step of the roadmap is started.</li><li class="dim">Inventor check', self.card({}))
        self.assertEqual(progress.tasks_took([]), ''); self.assertEqual(progress.tasks_took([60, 7200]), 'the last tasks took 1m and 2h00m')
        self.assertEqual(progress.tasks_took([300]), 'the last task took 5m')

    def test_a_card_that_fails_keeps_the_page(self):
        progress.write(self.tmp.name, self.data, self.roadmap, git=False, now=NOW, work=lambda now: {'sessions': 5})
        text = open(os.path.join(self.tmp.name, 'progress.html')).read()
        self.assertIn('<p class="dim reports">Who works, what is next and what waits could not be shown.</p>', text)
        self.assertIn('70.0 %', text)
        self.assertEqual(progress.now_text({'sessions': 5}, ROADMAP, [], NOW), 'who works, what is next and what waits could not be shown')

    def test_checks_that_run(self):
        run = progress.states(self.tmp.name, NOW)
        self.assertEqual(progress.checks_going(run, None), ['Inventor check: 3 of 4 parts, about 10m left'])
        kind = {'noun': 'designs'}
        fusion = {'finished': True, 'done': 1200, 'total': 1200, 'left': None, 'kind': kind,
                  'opened': {'finished': False, 'done': 1572, 'total': 0, 'left': None, 'kind': {'noun': 'files opened as designs'}}}
        self.assertEqual(progress.checks_going({}, fusion), ['Fusion check: 1,572 of ? files opened as designs'])
        self.assertEqual(progress.checks_going(None, dict(fusion, finished=False, left=4620.0)), ['Fusion check: 1,200 of 1,200 designs, about 1h17m left'])
        self.assertEqual(progress.checks_going(None, dict(fusion, finished=False, left=4620.0, paused=True)), ['Fusion check: 1,200 of 1,200 designs, paused'])
        self.assertEqual(progress.checks_going({}, dict(fusion, opened=dict(fusion['opened'], finished=True))), [])

    def test_command(self):
        self.status()
        with contextlib.redirect_stdout(io.StringIO()) as out, mock.patch.object(progress, 'gh_issues', lambda: None), mock.patch.object(progress, 'last_commits', lambda: []), \
                mock.patch.object(progress.process, 'at_work', lambda *a, **k: WORK), mock.patch.object(progress.datetime, 'datetime', mock.Mock(wraps=datetime.datetime, now=lambda: NOW)):
            progress.main(['--out', self.tmp.name, '--data', self.data, '--roadmap', self.roadmap])
        self.assertIn('\n%s\n%s\n' % (TEXT, os.path.join(self.tmp.name, 'progress.html')), out.getvalue())
        self.assertIn('<b>the loop</b>', open(os.path.join(self.tmp.name, 'progress.html')).read())
        with contextlib.redirect_stdout(io.StringIO()) as out, mock.patch.object(progress, 'gh_issues', lambda: None), mock.patch.object(progress, 'last_commits', lambda: []):
            progress.main(['--out', self.tmp.name, '--data', self.data, '--roadmap', self.roadmap])
        self.assertNotIn('at work', out.getvalue())                                                        # the tests' own folder holds no session
        self.assertIn('\nnext:\n  Parts: Loft feature\n', out.getvalue())


if __name__ == '__main__':
    unittest.main()
