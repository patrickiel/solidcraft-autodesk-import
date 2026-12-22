"""tools/release.py: what verifies a SolidCraft version and what its release says (no SolidCraft needed)."""
import os, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'tools'))
import release

RUN = {'run': 55, 'commit': 'abc1234', 'date': '2026-11-27', 'solidcraft': '0.49.1', 'parts': 100, 'exact': 40,
       'within_tolerance': 2, 'import_only': 20, 'differs': 30, 'no_reference': 5, 'no_solid': 3,
       'distinct_exact': 30, 'assemblies': {'assemblies': 10, 'exact': 6}}


class Release(unittest.TestCase):
    def test_the_workshop_listing_names_the_plugin_as_it_is(self):
        import json
        w, m = json.load(open(release.WORKSHOP)), json.load(open(release.MANIFEST))
        self.assertEqual(w['version'], m['version'])                     # the Workshop lists by tag
        self.assertEqual(w['min_app_version'], release.supported()[0])
        self.assertEqual(w['permissions'], sorted(k for k, v in m['runtime']['permissions'].items() if v))
        self.assertEqual([f['asset'] for f in w['files'] if f['role'] == 'package'], ['autodesk-import.zip'])
        for f in w['files']:
            if 'path' in f: self.assertTrue(os.path.exists(os.path.join(release.ROOT, f['path'])), f['path'])

    def test_set_version_moves_the_workshop_listing_too(self):
        import shutil, tempfile
        with tempfile.TemporaryDirectory() as d:
            saved = release.MANIFEST, release.CARGO, release.WORKSHOP
            try:
                for name in ('MANIFEST', 'CARGO', 'WORKSHOP'):
                    copy = os.path.join(d, os.path.basename(getattr(release, name)))
                    shutil.copy(getattr(release, name), copy); setattr(release, name, copy)
                release.set_version('9.8.7', '1.2.3')
                text = open(release.WORKSHOP).read()
                self.assertIn('"version": "9.8.7"', text)
                self.assertIn('"min_app_version": "1.2.3"', text)
                self.assertIn('"version": "9.8.7"', open(release.MANIFEST).read())
            finally:
                release.MANIFEST, release.CARGO, release.WORKSHOP = saved

    def test_claude_md_names_the_supported_version(self):
        version, about = release.supported()
        self.assertRegex(version, r'^\d+\.\d+\.\d+$')
        self.assertIn('solidcraft/', about)
        self.assertIn('craft:plugin@', about)

    def test_versions(self):
        self.assertEqual(release.next_version('0.1.0', [], '0.49.1'), '0.1.0')
        done = [{'version': '0.1.0', 'solidcraft': '0.49.1'}]
        self.assertEqual(release.next_version('0.1.0', done, '0.50.0'), '0.2.0')
        self.assertEqual(release.next_version('0.1.0', done, '0.49.1'), '0.1.1')

    def test_evidence_holds(self):
        self.assertEqual(release.evidence(RUN, '0.49.1', '0.49.1', [], []), [])

    def test_each_gap_stops_it(self):
        def stops(**kw):
            a = dict(run=RUN, sc_installed='0.49.1', sc_supported='0.49.1', entries=[], changed=[])
            a.update(kw)
            return release.evidence(**a)
        self.assertTrue(stops(sc_supported='0.48.1'))                     # not moved to the new version
        self.assertTrue(stops(run=dict(RUN, solidcraft='0.48.1')))        # run on the old version
        self.assertTrue(stops(run={k: v for k, v in RUN.items() if k != 'solidcraft'}))
        self.assertTrue(stops(run={k: v for k, v in RUN.items() if k != 'assemblies'}))
        self.assertTrue(stops(changed=['crates/inventor-core/src/lib.rs']))   # code after the run
        self.assertTrue(stops(sc_installed=None))
        same = [{'version': '0.1.0', 'solidcraft': '0.49.1', 'run': 55, 'counts': release.counts(RUN)}]
        self.assertTrue(stops(entries=same))                              # verified already

    def test_the_notes_name_fusion_and_its_run(self):
        f = {'run': 5, 'date': '2026-12-03', 'designs': 100, 'files': 40, 'solids': 90,
             'opened': {'files': 40, 'exact': 30, 'incomplete': 9, 'differs': 0}, 'plugin': {'exact': 29, 'refused': 2}}
        text = release.notes('0.3.0', '0.54.1', 'x', RUN, None, [], None, f)
        self.assertIn('`.f3d`, `.f3z`', text)
        self.assertIn('Fusion, run 5 (2026-12-03): 100 designs in 40 files; 90 (90.0 %)', text)
        self.assertIn('30 of 40 files exact, 9 incomplete', text)
        self.assertIn('through the plugin 29 exact, 2 refused', text)

    def test_fusions_run_must_be_on_the_installed_solidcraft(self):
        self.assertEqual(release.fusion_stop({'run': 5, 'solidcraft': '0.54.1-1-2'}, '0.54.1'), [])
        self.assertEqual(release.fusion_stop({'run': 5, 'solidcraft': '0.54.1'}, '0.54.1'), [])
        self.assertIn('0.52.0', release.fusion_stop({'run': 4, 'solidcraft': '0.52.0-1-2'}, '0.54.1')[0])
        self.assertTrue(release.fusion_stop(None, '0.54.1'))

    def test_a_fall_needs_a_reason(self):
        better = dict(RUN, exact=45)
        before = [{'version': '0.1.0', 'solidcraft': '0.48.1', 'run': 50, 'counts': release.counts(better)}]
        self.assertTrue(release.evidence(RUN, '0.49.1', '0.49.1', before, []))
        self.assertEqual(release.evidence(RUN, '0.49.1', '0.49.1', before, [], accept_drop='kernel change'), [])
        text = release.notes('0.2.0', '0.49.1', 'x', RUN, before[0], [], 'kernel change')
        self.assertIn('parts exact 45 → 40', text)
        self.assertIn('kernel change', text)

    def test_a_fall_by_files_that_ran_out_of_time_is_none(self):
        better = dict(RUN, exact=42, distinct_exact=31, assemblies={'assemblies': 10, 'exact': 7})
        before = [{'version': '0.1.0', 'solidcraft': '0.48.1', 'run': 50, 'counts': release.counts(better)}]
        # the row's new timeouts (tools/record_run.py): a result in the run before, TIMEOUT in this one
        late = [{'file': 'a.ipt', 'before': 'EXACT', 'distinct': True}, {'before': 'EXACT'}, {'file': 'c.ipt', 'before': 'IMPORT ONLY'}]
        run = dict(RUN, new_timeouts=late, assemblies=dict(RUN['assemblies'], new_timeouts=[{'file': 'd.iam', 'before': 'ASSEMBLY EXACT'}]))
        self.assertEqual(release.evidence(run, '0.49.1', '0.49.1', before, []), [])      # 42 → 40 parts, 31 → 30 names, 7 → 6 assemblies
        same = [dict(before[0], solidcraft='0.49.1')]        # only the round that moves to a new SolidCraft starts every file again
        self.assertIn('parts exact 42 → 40 (2 ran out of time)', release.evidence(run, '0.49.1', '0.49.1', same, [])[0])
        text = release.notes('0.2.0', '0.49.1', 'x', run, before[0], [], None)
        self.assertIn('parts exact 42 → 40 (2 ran out of time)', text)
        self.assertIn('time limit): a.ipt, d.iam and 1 not named here.', text)      # a private upload's file has no name in the row
        self.assertNotIn('c.ipt', text)                                 # it counted in no count that fell
        self.assertNotIn('Why:', text)
        stop = release.evidence(dict(run, exact=39), '0.49.1', '0.49.1', before, [])       # one more than ran out of time
        self.assertEqual(len(stop), 1)
        self.assertIn('parts exact 42 → 39 (2 ran out of time)', stop[0])
        self.assertNotIn('assemblies exact', stop[0])
        self.assertEqual(release.evidence(dict(run, exact=39), '0.49.1', '0.49.1', before, [], accept_drop='why'), [])
        # a file that was not exact before, and a name that was no distinct exact part, explain nothing
        self.assertTrue(release.evidence(dict(RUN, new_timeouts=late[2:]), '0.49.1', '0.49.1', before, []))
        once = dict(run, new_timeouts=[{'file': 'a.ipt', 'before': 'EXACT'}, {'file': 'b.ipt', 'before': 'EXACT'}])
        self.assertIn('distinct parts exact 31 → 30', release.evidence(once, '0.49.1', '0.49.1', before, [])[0])
        # a file whose process a signal ended did not run out of time: it explains no fall and is not named as one
        cut = dict(run, new_timeouts=[late[0], {'file': 'b.ipt', 'before': 'EXACT', 'ended': True}])
        stop = release.evidence(cut, '0.49.1', '0.49.1', before, [])
        self.assertEqual(len(stop), 1)
        self.assertIn('parts exact 42 → 40 (1 ran out of time, 1 ended by a signal)', stop[0])
        self.assertNotIn('distinct parts exact', stop[0])
        self.assertNotIn('b.ipt', release.notes('0.2.0', '0.49.1', 'x', cut, before[0], [], 'why'))

    def test_claude_md_names_the_evening_of_the_weekly_move(self):
        day = release.move_from()
        self.assertIsNotNone(day)                                       # the sentence `status` reads the evening from
        self.assertTrue(0 <= day[0] < 7 and 0 <= day[1] < 24 and 0 <= day[2] < 60)
        self.assertEqual(release.move_from('itself, once\n  a week, from Sunday\n  7:30 on'), (6, 7, 30))    # however the line breaks
        self.assertIsNone(release.move_from('once a week, from Someday 18:00 on'))

    def test_the_weekly_move_is_due_from_the_named_evening(self):
        import datetime
        at, friday = (lambda *a: datetime.datetime(2026, 12, *a)), (4, 18, 0)
        # out on a Tuesday: due from that week's Friday evening, and the move takes the newest by then
        out = [('0.69.1', at(22, 2, 20)), ('0.69.2', at(24, 9, 0)), ('0.68.0', at(19, 4, 0))]
        self.assertEqual(release.move_due('0.68.0', out, friday), ('0.69.2', at(25, 18, 0)))
        self.assertEqual(release.move_due('0.68.0', [('0.69.1', at(25, 17, 59))], friday), ('0.69.1', at(25, 18, 0)))
        self.assertEqual(release.move_due('0.68.0', [('0.69.1', at(25, 18, 1))], friday),
                         ('0.69.1', datetime.datetime(2027, 1, 1, 18, 0)))                # that evening has begun: the next
        self.assertIsNone(release.move_due('0.69.2', out, friday))
        self.assertIsNone(release.move_due('0.68.0', [], friday))
        self.assertGreater(release.key('0.10.0'), release.key('0.9.9'))

    def test_the_copy_in_use_is_switched_and_only_the_one_before_is_kept(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            saved, release.COPIES = release.COPIES, d
            try:
                for name in ('0.67.0', '0.68.0', '0.69.1', 'notes', '.fetch-x'): os.mkdir(os.path.join(d, name))
                release.use('0.68.0')
                self.assertEqual(os.readlink(os.path.join(d, 'current')), '0.68.0')
                self.assertEqual(sorted(os.listdir(d)), ['.fetch-x', '0.68.0', 'current', 'notes'])    # only folders named as versions go
                os.mkdir(os.path.join(d, '0.69.1'))
                release.use('0.69.1')
                self.assertEqual(os.path.realpath(os.path.join(d, 'current')), os.path.realpath(os.path.join(d, '0.69.1')))
                self.assertEqual(sorted(os.listdir(d)), ['.fetch-x', '0.68.0', '0.69.1', 'current', 'notes'])   # 0.68.0 to go back to
                release.use('0.69.1')                                   # fetched once more: it stays there to go back to
                self.assertEqual(sorted(os.listdir(d)), ['.fetch-x', '0.68.0', '0.69.1', 'current', 'notes'])
            finally:
                release.COPIES = saved

    def test_fetch_takes_the_newest_release_and_a_copy_on_the_disk_with_no_network(self):
        import contextlib, io, tempfile, types
        from unittest import mock
        out = [('0.69.1', None), ('0.68.0', None), ('0.9.9', None)]         # SolidCraft's releases that are no prereleases

        def asked(*cmd, **kw): raise AssertionError('asked beyond the disk: %s' % ' '.join(cmd))
        with tempfile.TemporaryDirectory() as d, mock.patch.object(release, 'COPIES', d), mock.patch.object(release, 'sh', asked), \
                mock.patch.object(release, 'stable_releases', lambda: out), contextlib.redirect_stdout(io.StringIO()), \
                mock.patch.object(release, 'STATUS', os.path.join(d, 'STATUS.md')):          # no list: nothing is held
            for v in ('0.68.0', '0.69.1'):
                os.makedirs(os.path.join(d, v, 'usr', 'bin'))
                open(os.path.join(d, v, 'usr', 'bin', 'solidcraft-cli'), 'w').close()
            os.symlink('0.69.1', os.path.join(d, 'current'))                # in use; 0.68.0 is the copy before it
            current = lambda: os.readlink(os.path.join(d, 'current'))
            with mock.patch.object(release, 'busy', lambda everywhere=False: []):
                release.cmd_fetch(types.SimpleNamespace(version='v0.68.0'))
                self.assertEqual(current(), '0.68.0')
                release.cmd_fetch(types.SimpleNamespace(version=None))      # none named: the highest version, not the last one made
                self.assertEqual(current(), '0.69.1')
                with self.assertRaises(SystemExit): release.cmd_fetch(types.SimpleNamespace(version='newest'))
            with mock.patch.object(release, 'busy', lambda everywhere=False: ['4711'] * everywhere):
                with self.assertRaises(SystemExit): release.cmd_fetch(types.SimpleNamespace(version='0.68.0'))
            self.assertEqual(current(), '0.69.1')                           # a check runs somewhere: it ends on the SolidCraft it started with
            self.assertEqual(sorted(os.listdir(d)), ['0.68.0', '0.69.1', 'current'])

    def test_a_move_the_owners_list_holds_is_not_fetched(self):
        import tempfile, types
        from unittest import mock
        status = ('# Status\n\n## Waiting for the owner\n\n'
                  '- **SolidCraft 0.69.1 is held until the waiting branches are measured.**\n'
                  '  On SolidCraft 0.68.0 a sample is short.\n- Another question?\n\n'
                  '## Now\n\n- SolidCraft 0.70.0 is held here, which is not that list\n')
        self.assertTrue(release.move_held('0.68.0', status))
        self.assertFalse(release.move_held('0.69.1', status))                # the move is made: the item holds nothing newer
        self.assertFalse(release.move_held('0.68.0', status.replace('is held', 'is out')))
        self.assertFalse(release.move_held('0.68.0', status.replace('## Waiting for the owner', '## Open')))
        self.assertFalse(release.move_held('0.68.0', '# Status\n'))
        with tempfile.TemporaryDirectory() as d, mock.patch.object(release, 'COPIES', os.path.join(d, 'copies')), \
                mock.patch.object(release, 'STATUS', os.path.join(d, 'STATUS.md')), \
                mock.patch.object(release, 'supported', lambda text=None: ('0.68.0', [])), \
                mock.patch.object(release, 'busy', lambda everywhere=False: []):
            with open(release.STATUS, 'w') as f: f.write(status)
            with self.assertRaises(SystemExit) as stop: release.cmd_fetch(types.SimpleNamespace(version='0.69.1'))
            self.assertIn('is held', str(stop.exception))
            self.assertFalse(os.path.exists(release.COPIES))                 # nothing was fetched, nothing switched

    def test_a_session_gets_the_projects_solidcraft_first_in_its_path_once(self):
        import subprocess
        scdata = release.scdata
        line = subprocess.run([sys.executable, os.path.join(release.ROOT, 'tools', 'scdata.py')], capture_output=True, text=True, check=True).stdout
        got = subprocess.run(['bash', '-c', line + line + 'printf %s "$PATH"'], capture_output=True, text=True, check=True,
                             env={'PATH': '/usr/bin:/bin'}).stdout
        self.assertEqual(got, '%s:/usr/bin:/bin' % scdata.BIN)          # the hook says the line at every start of a session
        self.assertEqual(os.environ['PATH'].split(os.pathsep).count(str(scdata.BIN)), 1)     # and every tool that imports scdata has it
        self.assertNotIn(os.sep + '.claude' + os.sep, str(scdata.MAIN) + os.sep)        # a worktree runs the main checkout's copy

    def test_notes_name_the_version_first(self):
        text = release.notes('0.2.0', '0.49.1', 'design document `solidcraft/68`', RUN, None, ['feat(import): x'], None)
        self.assertTrue(text.startswith('# Autodesk Import 0.2.0 for SolidCraft 0.49.1\n'))
        self.assertIn('**Verified for SolidCraft 0.49.1**', text)
        for asset in ('autodesk-import.zip', 'batch-import.sh', 'batch-import.cmd', 'autodesk2sc-'):
            self.assertIn(asset, text)
        self.assertIn('- feat(import): x', text)


if __name__ == '__main__':
    unittest.main()
