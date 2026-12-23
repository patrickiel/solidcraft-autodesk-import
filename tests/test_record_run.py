"""tools/record_run.py counts a report and writes the table and the chart (no SolidCraft needed)."""
from unittest import mock
import json, os, re, sys, tempfile, unittest, xml.dom.minidom
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'tools'))
import record_run



def setUpModule():
    # Fusion's recorded runs are each test's own: none unless it writes them
    # and no test writes the repository's README
    global FUSION_SAVED, FUSION_TMP
    FUSION_SAVED, FUSION_TMP = (record_run.FUSION_DATA, record_run.README), tempfile.TemporaryDirectory()
    record_run.FUSION_DATA, record_run.README = (os.path.join(FUSION_TMP.name, n) for n in ('results-fusion.json', 'README.md'))


def tearDownModule():
    record_run.FUSION_DATA, record_run.README = FUSION_SAVED
    FUSION_TMP.cleanup()


class Fusion(unittest.TestCase):
    def test_a_fusion_run_is_counted_in_designs(self):
        with tempfile.TemporaryDirectory() as tmp:
            report = os.path.join(tmp, 'check-fusion.json')
            rows = [{'file': 'a.f3d', 'design': '', 'result': 'SOLIDS', 'solids': 3, 'others': 1},
                    {'file': 'b.f3z', 'design': '1.f3d', 'result': 'SOLIDS', 'solids': 1, 'others': 0},
                    {'file': 'b.f3z', 'design': '2.f3d', 'result': 'NO REFERENCE', 'solids': 0, 'others': 0},
                    {'file': 'c.f3d', 'design': '', 'result': 'NO SOLID', 'solids': 0, 'others': 0}]
            json.dump({'files': 3, 'sample': None, 'solidcraft': 'b1', 'designs': rows}, open(report, 'w'))
            run, sample = record_run.measure_fusion(report)
            self.assertEqual((run['designs'], run['files'], run['solids'], run['no_reference'], run['no_solid'], run['bodies'], sample), (4, 3, 2, 1, 1, 4, None))
            json.dump({'files': 1, 'sample': 'a sample of 1 files', 'designs': rows[:1]}, open(report, 'w'))
            self.assertEqual(record_run.measure_fusion(report)[1], 'a sample of 1 files')
            opened = lambda result, placed: {'result': result, 'totals': {'bodies': 2, 'bodies_placed': placed, 'occurrences': 3, 'placed': 3}}
            both = [dict(rows[0], opened=opened('DESIGN EXACT', 2)), rows[1], dict(rows[2], opened=opened('DESIGN INCOMPLETE', 1)), rows[3]]
            json.dump({'files': 3, 'sample': None, 'designs': both}, open(report, 'w'))
            self.assertNotIn('history', record_run.measure_fusion(report)[0])      # no file has a history record: nothing is said
            with mock.patch.object(record_run.sys.modules.setdefault('check_fusion', __import__('check_fusion')), 'history_counts',
                                   return_value=(2, 1, 1, 9, 4, 0, 0)):
                self.assertEqual(record_run.measure_fusion(report)[0]['history'], {'whole': 1, 'partly': 1, 'components': 9, 'kept': 4})
            with mock.patch.object(record_run.sys.modules['check_fusion'], 'history_counts', return_value=(2, 1, 1, 9, 4, 1, 3, 1, 7)):
                self.assertEqual(record_run.measure_fusion(report)[0]['history'],
                                 {'whole': 1, 'partly': 1, 'components': 9, 'kept': 4, 'base_only': 3, 'no_history': 7})
            o = record_run.measure_fusion(report)[0]['opened']
            self.assertEqual((o['files'], o['exact'], o['incomplete'], o['bodies'], o['occurrences']),
                             (2, 1, 1, {'distinct': 4, 'places': 3}, {'read': 6, 'placed': 6}))
            text = ''.join(record_run.fusion_section([dict(run, run=1, date='2026-12-02', commit='abc', change='x', opened=o)]))
            self.assertIn('### Opened as designs', text)
            self.assertIn('| 1 | 2026-12-02 | 2 | **50.0 %** | 50.0 % |', text)
            self.assertNotIn('plugin', record_run.measure_fusion(report)[0])       # a run without the third stage records none
            self.assertNotIn('### Through the plugin', text)
            self.assertNotIn('Not in the plugin', text)
            # the third stage (--plugin): what the plugin gives for each file, counted apart
            through = [dict(both[0], opened=dict(both[0]['opened'], plugin={'result': 'PLUGIN EXACT'})), both[1],
                       dict(both[2], opened=dict(both[2]['opened'], plugin={'result': 'REFUSED'})), both[3]]
            json.dump({'files': 3, 'sample': None, 'designs': through}, open(report, 'w'))
            got = record_run.measure_fusion(report)[0]
            self.assertEqual(got['opened'], o)
            self.assertEqual(got['plugin'], {'files': 2, 'exact': 1, 'incomplete': 0, 'unchecked': 0, 'differs': 0, 'no_reference': 0, 'no_solid': 0,
                                             'refused': 1, 'timeout': 0, 'error': 0})
            text = ''.join(record_run.fusion_section([dict(run, run=1, date='2026-12-02', commit='abc', change='x', opened=o),
                                                      dict(run, run=2, date='2026-12-03', commit='abd', change='y', opened=o, plugin=got['plugin'])]))
            self.assertIn('### Through the plugin', text)
            self.assertIn('1 of 2 files exact in run 2, 1 refused.', text)
            self.assertIn('| Run | Date | Files | Exact | Incomplete | Unchecked | Differs | No reference | No solid | Refused | Timeout | Error |', text)
            self.assertIn('| 2 | 2026-12-03 | 2 | **50.0 %** | 0.0 % | 0.0 % | 0.0 % | 0.0 % | 0.0 % | 50.0 % | 0.0 % | 0.0 % |', text)
            self.assertIn('| 1 | 2026-12-02 | – | – | – | – | – | – | – | – | – | – |', text)      # a run without the stage: dashes
            self.assertIn('No run yet', ''.join(record_run.fusion_section([])))
            recorded = dict(run, run=1, date='2026-12-02', commit='abc', change='the first run')
            text = ''.join(record_run.fusion_section([recorded]))
            self.assertIn('| **Solids** | 2 | 50.0 % |', text)
            self.assertIn('- **Fusion run 1** (`abc`): the first run', text)


COMPONENT = lambda how, reason=None: dict({'outcome': how, 'checked': how == 'history'}, **({'reason': reason} if reason else {}))
FILE = lambda outcome, *components: {'outcome': outcome, 'checked': KEPT in components, 'components': list(components)}
KEPT, LOST, BASE = COMPONENT('history'), COMPONENT('solids', 'feature-kind'), COMPONENT('solids', 'base-features-only')
READERS = {'inventor': {'readers': [{'name': 'Reader <A>', 'version': '1.2', 'date': '2026-11-28', 'full': 5, 'base': 20},
                                    {'name': 'Reader B', 'version': '3', 'date': '2026-11-28', 'full': None, 'base': 20}]},
           'fusion': {'readers': []}}
INVENTOR = {'run': 5, 'date': '2026-12-01', 'parts': 24, 'no_solid': 4, 'plugin': {'history': 8, 'import_only': 7, 'exact_body': 4, 'history_unchecked': 5},
            'assemblies': {'assemblies': 4, 'exact': 3}}
FUSION = {'run': 2, 'date': '2026-12-02', 'plugin': {'files': 11, 'no_solid': 1, 'exact': 8,
                                                      'exact_by_history': {'whole': 2, 'no_history': 1, 'partly': 2, 'solids': 3}}}


class Overview(unittest.TestCase):
    """The README's picture and block: fully imported, shape only, not yet, of the files that hold a solid."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        path = lambda n: os.path.join(self.tmp.name, n)
        for name, value in (('CHART', path('overview.svg')), ('README', path('README.md')), ('READERS', path('readers.json'))):
            p = mock.patch.object(record_run, name, value); p.start(); self.addCleanup(p.stop)
        json.dump(READERS, open(record_run.READERS, 'w'))

    def test_the_split_of_a_run(self):
        self.assertEqual(record_run.split('inventor', INVENTOR), {'base': 20, 'full': 15, 'shape': 4, 'not_yet': 1})
        self.assertEqual(record_run.split('fusion', FUSION), {'base': 10, 'full': 3, 'shape': 5, 'not_yet': 2})
        self.assertIsNone(record_run.split('assemblies', INVENTOR))       # a run before the assemblies' was recorded
        self.assertEqual(record_run.split('assemblies', {'assemblies': {'imported': {'full': 1, 'shape': 2, 'not_yet': 1}}}),
                         {'base': 4, 'full': 1, 'shape': 2, 'not_yet': 1})

    def test_a_run_without_the_split_gives_none(self):
        self.assertIsNone(record_run.split('inventor', {'parts': 10, 'exact': 2}))
        self.assertIsNone(record_run.split('inventor', {'parts': 10, 'no_solid': 1, 'plugin': {'history': 9}}))
        old = {'run': 3, 'plugin': {'files': 11, 'no_solid': 1, 'exact': 8}}
        self.assertIsNone(record_run.split('fusion', old))
        self.assertEqual(record_run.last_split('fusion', [FUSION, old])[0], FUSION)      # the last run that has it
        self.assertEqual(record_run.last_split('fusion', [old]), (None, None))
        self.assertIn('Not measured yet', record_run.overview({'inventor': record_run.split('inventor', INVENTOR), 'fusion': None}))
        record_run.overview({})

    def test_the_exact_files_by_what_became_of_their_history(self):
        of = lambda h, result='PLUGIN EXACT': {'result': result, 'history': h}
        rows = [of(FILE('history', KEPT)), of(FILE('history', KEPT, BASE)), of(dict(BASE, components=[BASE])), of(FILE('partly', KEPT, LOST)),
                of(FILE('solids', LOST)), of(None), of(FILE('history', KEPT), 'PLUGIN INCOMPLETE')]
        self.assertEqual(record_run.exact_by_history(rows), {'whole': 2, 'no_history': 1, 'partly': 1, 'solids': 2})
        self.assertIsNone(record_run.exact_by_history([of(None)]))        # a report that tells no history: nothing recorded

    def test_the_picture_and_the_block(self):
        open(record_run.README, 'w').write('before\n<!-- overview: x -->\nold\n<!-- /overview -->\nafter\n')
        record_run.write_overview([INVENTOR], [FUSION])
        svg, text = open(record_run.CHART).read(), open(record_run.README).read()
        xml.dom.minidom.parseString(svg)
        for said in ('>75 %<', '>20 %<', '>5 %<', '>30 %<', '>50 %<', '>Reader &lt;A&gt;<', '>25 %<', 'Other readers: not measured yet'):
            self.assertIn(said, svg)
        self.assertEqual([svg.count(f'height="13" rx="2.5" class="{k}"') for k in ('full', 'shape', 'not_yet')], [105, 70, 25])
        self.assertNotIn('Reader B', svg + text)                          # no number: left out
        self.assertTrue(text.startswith('before\n<!-- overview: x -->\n<p') and text.endswith('<!-- /overview -->\nafter\n'))
        self.assertIn('10 real Fusion designs (run of 2 December 2026) and 20 real Inventor parts (run of 1 December 2026)', text)
        self.assertIn('Of 4 real Inventor assemblies, 75 % open with every part in its place.', text)
        self.assertIn('Reader <A> 1.2 (28 November 2026).', text)
        # a reader's first count for the other system needs no code
        json.dump(dict(READERS, fusion={'readers': [{'name': 'Reader C', 'version': '2', 'date': '2027-01-02', 'full': 4, 'base': 5}]}), open(record_run.READERS, 'w'))
        record_run.write_overview([INVENTOR], [FUSION])
        self.assertIn('>80 %<', open(record_run.CHART).read())
        self.assertIn('Other Fusion readers, by version and day of the test: Reader C 2 (2 January 2027).', open(record_run.README).read())


class Repository(unittest.TestCase):
    """What is committed follows the recorded runs."""
    docs = os.path.join(record_run.ROOT, 'docs')

    def test_the_recorded_runs_have_their_split(self):
        load = lambda name: {r['run']: r for r in json.load(open(os.path.join(self.docs, name)))}
        inventor, fusion = load('results.json'), load('results-fusion.json')
        self.assertEqual(record_run.split('inventor', inventor[77]), {'base': 16948, 'full': 12584, 'shape': 3867, 'not_yet': 497})
        self.assertEqual(fusion[15]['plugin']['exact_by_history'], {'whole': 149, 'no_history': 89, 'partly': 89, 'solids': 227})
        self.assertEqual(record_run.split('fusion', fusion[15]), {'base': 687, 'full': 238, 'shape': 316, 'not_yet': 133})
        self.assertIsNone(record_run.split('fusion', fusion[14]))

    def test_the_picture_and_the_readme_are_the_latest_runs(self):
        runs, fruns = (json.load(open(os.path.join(self.docs, n))) for n in ('results.json', 'results-fusion.json'))
        splits = {'fusion': record_run.last_split('fusion', fruns)[1], 'inventor': record_run.last_split('inventor', runs)[1]}
        self.assertEqual(open(os.path.join(self.docs, 'img', 'overview.svg'), encoding='utf-8').read(), record_run.overview(splits),
                         'run tools/record_run.py --render')
        self.assertIn(record_run.readme_block(runs, fruns), open(os.path.join(record_run.ROOT, 'README.md'), encoding='utf-8').read())

    def test_the_readme_names_only_pictures_that_exist(self):
        text = open(os.path.join(record_run.ROOT, 'README.md'), encoding='utf-8').read()
        named = [n for n in re.findall(r'(?:src="|\]\()([^")]+\.(?:svg|png))', text) if not n.startswith('http')]
        self.assertIn('docs/img/overview.svg', named)
        for name in named + ['docs/img/' + n for n in record_run.svgpng.CHARTS]:
            self.assertTrue(os.path.exists(os.path.join(record_run.ROOT, name)), name)


class RecordRun(unittest.TestCase):
    def test_a_run_names_its_solidcraft_version(self):
        with tempfile.TemporaryDirectory() as tmp:
            report = os.path.join(tmp, 'check-report.json')
            self.assertIsNone(record_run.solidcraft_of(report))
            json.dump({'solidcraft': '0.49.1-258289760-1795608472'}, open(os.path.join(tmp, 'check-report.run.json'), 'w'))
            self.assertEqual(record_run.solidcraft_of(report), '0.49.1')

    def test_a_row_lists_the_files_that_ran_out_of_time_by_name_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            parts = [{'part': 'src/a/x.ipt', 'result': 'TIMEOUT'}, {'part': 'src/b/x.ipt', 'result': 'EXACT'},
                     {'part': 'src/y.ipt', 'result': 'TIMEOUT'}, {'part': 'other/y.ipt', 'result': 'DIFFERS'},
                     {'part': 'upload-1/secret.ipt', 'result': 'TIMEOUT'}, {'part': 'src/z.ipt', 'result': 'TIMEOUT'},
                     {'part': 'src/w.ipt', 'result': 'EXACT'}]
            found = [{'file': 'src/a/x.ipt', 'before': 'EXACT'}, {'file': 'src/y.ipt', 'before': 'EXACT'},
                     {'file': 'upload-1/secret.ipt', 'before': 'EXACT'}, {'file': 'src/z.ipt', 'before': 'IMPORT ONLY'},
                     {'file': 'src/w.ipt', 'route': 'plugin', 'before': 'plugin gave history'}]
            got = record_run.late(found, parts, private={'upload-1'})
            self.assertEqual(got, [{'file': 'x.ipt', 'before': 'EXACT', 'distinct': True},      # x.ipt would be all exact again
                                   {'file': 'y.ipt', 'before': 'EXACT'},                        # another y.ipt differs anyway
                                   {'before': 'EXACT', 'distinct': True},                       # a private upload: counted, not named
                                   {'file': 'z.ipt', 'before': 'IMPORT ONLY'}])                 # the plugin's route alone: left out
            self.assertEqual(record_run.late(None, parts), [])
            cut = record_run.late([dict(found[0], ended=True)], parts, private={'upload-1'})
            self.assertEqual(cut, [{'file': 'x.ipt', 'before': 'EXACT', 'ended': True}])         # ended by a signal: no part to count back
            report = os.path.join(tmp, 'report.json'); json.dump(parts, open(report, 'w'))
            self.assertNotIn('new_timeouts', record_run.measure(report))                        # no record, or none: nothing in the row
            json.dump({'seconds': 5, 'new_timeouts': found[:1]}, open(os.path.join(tmp, 'report.run.json'), 'w'))
            self.assertEqual(record_run.measure(report)['new_timeouts'], [{'file': 'x.ipt', 'before': 'EXACT', 'distinct': True}])
            rows = [{'assembly': 'src/m.iam', 'result': 'TIMEOUT'}]
            block = record_run.measure_assemblies(rows, {'new_timeouts': [{'file': 'src/m.iam', 'before': 'ASSEMBLY EXACT'}]})
            self.assertEqual(block['new_timeouts'], [{'file': 'm.iam', 'before': 'ASSEMBLY EXACT'}])
            self.assertNotIn('new_timeouts', record_run.measure_assemblies(rows, {'new_timeouts': []}))

    def test_the_private_uploads_are_the_sources_whose_files_are_not_named(self):
        self.assertEqual(record_run.unnamed_sources('fusion'), {'issue-16-flangecutter', 'upload-1a251d540ef94d6e'})
        self.assertEqual(record_run.unnamed_sources('no-such-system'), set())

    def test_no_solid_has_a_column_of_its_own(self):
        with tempfile.TemporaryDirectory() as tmp:
            parts = [{'part': 'a.ipt', 'result': 'EXACT'}, {'part': 'b.ipt', 'result': 'NO REFERENCE'},
                     {'part': 'c.ipt', 'result': 'NO SOLID'}, {'part': 'd.ipt', 'result': 'TIMEOUT'}]
            report = os.path.join(tmp, 'report.json'); json.dump(parts, open(report, 'w'))
            run = record_run.measure(report)
            self.assertEqual((run['no_reference'], run['no_solid'], run['other']), (1, 1, 1))
            self.assertEqual(run['percent']['no_solid'], 25.0)
            old = {'run': 1, 'date': '2026-11-20', 'commit': 'abc', 'change': 'before', 'parts': 4, 'exact': 1,
                   'within_tolerance': 0, 'import_only': 0, 'differs': 0, 'no_reference': 2, 'other': 1,
                   'distinct_parts': 4, 'distinct_exact': 1}
            new = dict(run, run=2, date='2026-11-21', commit='def', change='after')
            saved = record_run.TABLE, record_run.CHART
            record_run.TABLE, record_run.CHART = os.path.join(tmp, 'RESULTS.md'), os.path.join(tmp, 'status.svg')
            try:
                record_run.render([old, new])
            finally:
                record_run.TABLE, record_run.CHART = saved
            table = open(os.path.join(tmp, 'RESULTS.md')).read()
            self.assertIn('| No reference | No solid | Other |', table)
            self.assertIn('| **Unchecked or failed** | **2** | **50.0 %** |', table)
            self.assertIn('| **Correct** | **2** | **50.0 %** |', table)
            self.assertIn('| &emsp;No solid in the file | 1 | 25.0 % |', table)
            self.assertIn('| 2 | 2026-11-21 | 4 | **50.0 %** | 25.0 % | 0.0 % | 0.0 % | 25.0 % | 25.0 % | 25.0 % | – |', table)
            self.assertIn('| 1 | 2026-11-20 | 4 | **25.0 %** | 25.0 % | 0.0 % | 0.0 % | 50.0 % | – | 25.0 % | – |', table)


def assembly(name, result, placed=3, left=None, constraints=None, plugin=None):
    """A row of check-assemblies.json as tools/check_assembly.py writes it."""
    r = {'assembly': name, 'file': '/x/' + name, 'set': 's', 'result': result, 'differences': [], 'left_out': left or {}, 'loss_codes': {},
         'totals': {'occurrences': placed + sum((left or {}).values()) + 1, 'placed': placed}, 'suppressed': 1,
         'bodies': {'expected': placed, 'measured': placed - 1, 'placement_only': 1, 'not_compared': 0}, 'seconds': 2}
    if constraints: r['constraints'] = constraints
    if plugin: r['plugin'] = {'result': plugin, 'left_out': {}, 'totals': {'placed': 1}}
    return r


ASSEMBLIES = [assembly('a.iam', 'ASSEMBLY EXACT', constraints={'read': 5, 'written': 3, 'left_out': {'assembly-constraint-refused': 1, 'assembly-constraint-kind': 1}}),
              assembly('b.iam', 'ASSEMBLY INCOMPLETE', left={'part-not-found': 2}),
              assembly('c.iam', 'NO REFERENCE', placed=0, left={'part-no-solid': 4}), assembly('d.iam', 'TIMEOUT', placed=0)]


class Kinds(unittest.TestCase):
    """Each kind of file is recorded apart: the parts as before, the assemblies in a block of their own."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); d = self.tmp.name
        self.report = os.path.join(d, 'check-report.json')
        json.dump([{'part': 'a.ipt', 'result': 'EXACT'}, {'part': 'b.ipt', 'result': 'DIFFERS'}], open(self.report, 'w'))
        json.dump({'importer': 'h1', 'solidcraft': 'b1', 'sample': False}, open(os.path.join(d, 'check-report.run.json'), 'w'))
        json.dump(ASSEMBLIES, open(os.path.join(d, 'check-assemblies.json'), 'w'))
        self.record = os.path.join(d, 'check-assemblies.run.json')
        json.dump({'importer': 'h1', 'solidcraft': 'b1', 'plugin': False, 'sample': False, 'seconds': 70, 'assemblies': 4}, open(self.record, 'w'))
        self.saved = record_run.TABLE, record_run.CHART

    def tearDown(self):
        record_run.TABLE, record_run.CHART = self.saved
        self.tmp.cleanup()

    def render(self, runs):
        record_run.TABLE, record_run.CHART = (os.path.join(self.tmp.name, n) for n in ('RESULTS.md', 'status.svg'))
        record_run.render(runs)
        return open(record_run.TABLE).read()

    def test_the_parts_phase_is_timed_when_its_record_says(self):
        self.assertNotIn('seconds', record_run.measure(self.report))      # a record written before the time was kept
        json.dump({'importer': 'h1', 'solidcraft': 'b1', 'sample': False, 'seconds': 120}, open(os.path.join(self.tmp.name, 'check-report.run.json'), 'w'))
        self.assertEqual(record_run.measure(self.report)['seconds'], 120)

    def test_the_assemblies_block(self):
        b = record_run.beside(self.report)['assemblies']
        self.assertNotIn('imported', b)
        self.assertEqual((b['assemblies'], b['exact'], b['incomplete'], b['no_reference'], b['timeout'], b['differs']), (4, 1, 1, 1, 1, 0))
        self.assertEqual(b['percent']['exact'], 25.0)
        self.assertEqual(b['occurrences'], {'read': 16, 'placed': 6, 'suppressed': 4, 'left_out': 6, 'left_out_by_reason': {'part-no-solid': 4, 'part-not-found': 2}})
        self.assertEqual(b['bodies'], {'expected': 6, 'measured': 2, 'placement_only': 4, 'not_compared': 0})
        self.assertEqual(b['constraints'], {'read': 5, 'written': 3, 'refused': 1, 'not_imported': 1})
        self.assertNotIn('plugin', b)
        self.assertEqual(b['seconds'], 70)
        self.assertEqual(record_run.sampled(self.report, {'assemblies': b}), [])

    def test_the_fully_imported_assemblies(self):
        split = {'full': 1, 'shape': 0, 'not_yet': 2, 'unknown': 1, 'nothing_to_place': 1}
        b = record_run.measure_assemblies(ASSEMBLIES, {'imported': split})
        self.assertEqual(b['imported'], split)
        self.assertEqual(record_run.split('assemblies', {'assemblies': b}), {'base': 3, 'full': 1, 'shape': 0, 'not_yet': 2})
        text = self.render([dict(record_run.measure(self.report), run=1, date='2026-11-20', commit='abc', change='x', assemblies=b)])
        self.assertIn('Fully imported (every part in place and itself fully imported): 1 of the 3 that hold a solid', text)
        self.assertIn('(of them 1 exact with a part whose answer is not known)', text)

    def test_what_the_plugin_would_give_is_counted_when_measured(self):
        rows = [dict(r, plugin={'result': 'ASSEMBLY EXACT', 'totals': {'placed': 2}}) for r in ASSEMBLIES]
        b = record_run.measure_assemblies(rows, {})
        self.assertEqual((b['plugin']['exact'], b['plugin']['placed'], b['percent']['plugin_exact']), (4, 8, 100.0))

    def test_another_importer_or_a_sample(self):
        json.dump({'importer': 'h2', 'solidcraft': 'b1', 'sample': False}, open(self.record, 'w'))
        self.assertEqual(record_run.beside(self.report), {})          # not mixed with the parts of another importer
        json.dump({'importer': 'h1', 'solidcraft': 'b1', 'sample': True}, open(self.record, 'w'))
        blocks = record_run.beside(self.report)
        self.assertEqual(record_run.sampled(self.report, blocks), ['assemblies'])

    def test_two_tables_and_the_old_runs(self):
        parts = record_run.measure(self.report)
        old = dict(parts, run=1, date='2026-11-20', commit='abc', change='parts only')
        table = self.render([old])
        self.assertIn('### Parts (.ipt)', table)
        self.assertIn('No run has measured the assemblies yet', table)
        new = dict(parts, run=2, date='2026-11-21', commit='def', change='with assemblies', assemblies=record_run.beside(self.report)['assemblies'])
        table = self.render([old, new])
        self.assertIn('| 2 | 2026-11-21 | 2 | **50.0 %** |', table)    # the parts' row as before
        self.assertIn('| 1 | 2026-11-20 | 2 | **50.0 %** |', table)
        asm = table[table.index('## All runs'):].split('### Assemblies (.iam)')[1]
        self.assertIn('| 2 | 2026-11-21 | 4 | **25.0 %** | 25.0 % | 0.0 % | 25.0 % | 25.0 % | 0.0 % | 6 of 16 | 2 of 6 | 3 of 5 | – |', asm)
        self.assertNotIn('| 1 |', asm)                                # an old run has no assemblies: absent, not zero
        self.assertIn('| **Exact** | **1** | **25.0 %** |', table)
        self.assertIn('Constraints: 5 read, 3 written, 1 refused by SolidCraft, 1 not imported.', table)
        later = dict(parts, run=3, date='2026-11-22', commit='ghi', change='parts only again')
        table = self.render([old, new, later])
        self.assertIn('Measured in run 2, not in run 3.', table)


if __name__ == '__main__':
    unittest.main()
