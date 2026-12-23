"""tools/check_fusion.py: which files are designs, what a run counts and compares (no SolidCraft,
no Fusion file needed)."""
import contextlib, io, json, os, stat, sys, tempfile, unittest, unittest.mock

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools')); sys.path.insert(0, os.path.join(ROOT, 'tests'))
import check_fusion


def row(file, result, design='', reasons=(), size=1000, solids=0, others=0):
    return {'file': file, 'design': design, 'result': result, 'reasons': list(reasons), 'solids': solids, 'others': others, 'bytes': size}


class Files(unittest.TestCase):
    def test_resource_forks_are_no_designs(self):
        with tempfile.TemporaryDirectory() as top:
            for name in ('a.f3d', 'b.F3Z', '._a.f3d', 'notes.txt', '__MACOSX/._c.f3d', '__MACOSX/c.f3d', 'sub/d.f3d'):
                path = os.path.join(top, name)
                os.makedirs(os.path.dirname(path), exist_ok=True)
                open(path, 'w').close()
            found = [check_fusion.label(p, [top]) for p in check_fusion.files([top])]
            self.assertEqual(found, ['a.f3d', 'b.F3Z', os.path.join('sub', 'd.f3d')])


class Report(unittest.TestCase):
    rows = [row('a.f3d', 'SOLIDS', solids=3, others=1),
            row('b.f3z', 'SOLIDS', '1.f3d', solids=1),
            row('b.f3z', 'INCOMPLETE', '2.f3d', ['spline-surface (VBL_SURF)'], size=500),
            row('c.f3d', 'NO REFERENCE', reasons=['spline-surface (VBL_SURF)', 'SolidCraft turns faces of the stored solid over'], size=90000),
            row('d.f3d', 'NO SOLID')]

    def test_the_summary_counts_designs_not_files(self):
        self.assertEqual(check_fusion.summary(self.rows, 4),
                         'Fusion designs (.f3d, .f3z): 5 designs in 4 files: 2 SOLIDS, 1 INCOMPLETE, 1 NO REFERENCE, 1 NO SOLID')

    def test_the_losses_of_the_choice_of_bodies_are_counted(self):
        loss = lambda code, count: {'code': code, 'count': count, 'message': ''}
        rows = [dict(self.rows[0], losses=[loss('bodies-not-chosen', 1)]),
                dict(self.rows[1], losses=[loss('blob-unnamed', 3), loss('bodies-not-chosen', 1)]), self.rows[2]]
        text = check_fusion.markdown(rows, 2, None, '')
        self.assertIn('| blob-unnamed | 1 | 3 |', text)
        self.assertIn('| bodies-not-chosen | 2 | 2 |', text)
        self.assertNotIn('choice of the bodies', check_fusion.markdown(self.rows, 4, None, ''))

    def test_blockers_name_the_smallest_file(self):
        found = check_fusion.blockers(self.rows)
        self.assertEqual([(why, n, check_fusion.key(r)) for why, n, r in found],
                         [('spline-surface (VBL_SURF)', 2, 'b.f3z!2.f3d'), ('SolidCraft turns faces of the stored solid over', 1, 'c.f3d')])

    def test_a_refusal_by_solidcraft_counts_once_whatever_file_and_faces_it_names(self):
        a = 'SolidCraft cannot measure the stored solid: error: BREP.1.smb.step: the operation failed: STEP import: no bodies (solid #11375: not imported: pcurves failed on 1 of 250 faces; first: face #11130: x)'
        b = 'SolidCraft cannot measure the stored solid: error: BREP.2.smbh.step: the operation failed: STEP import: no bodies (solid #12: not imported: pcurves failed on 3 of 267 faces (face #218, face #7595); first: y)'
        self.assertEqual(check_fusion.kind(a), 'SolidCraft cannot measure the stored solid: pcurves failed')
        found = check_fusion.blockers([row('a.f3d', 'NO REFERENCE', reasons=[a]), row('b.f3d', 'NO REFERENCE', reasons=[b], size=10)])
        self.assertEqual([(why, n, r['file']) for why, n, r in found], [('SolidCraft cannot measure the stored solid: pcurves failed', 2, 'b.f3d')])
        self.assertEqual(check_fusion.kind('lump with several shells'), 'lump with several shells')

    def test_changes_against_the_run_before(self):
        before = [row('a.f3d', 'INCOMPLETE'), row('b.f3z', 'SOLIDS', '1.f3d'), row('b.f3z', 'SOLIDS', '2.f3d'), row('c.f3d', 'INCOMPLETE')]
        gained, lost, moves = check_fusion.changes(self.rows, before)
        self.assertEqual((gained, lost), (['a.f3d'], ['b.f3z!2.f3d']))
        self.assertEqual(moves[('INCOMPLETE', 'NO REFERENCE')], 1)      # d.f3d is new: no move
        text = check_fusion.markdown(self.rows, 4, before, '')
        self.assertIn('Against the run before: 1 became SOLIDS, 1 no longer SOLIDS; 1 INCOMPLETE -> NO REFERENCE.', text)
        self.assertIn('4 solid bodies carried over', text)
        self.assertIn('| spline-surface (VBL_SURF) | 2 | `b.f3z!2.f3d` (0 KB) |', text)


def opened(result, differences=(), **more):
    return dict({'result': result, 'differences': list(differences), 'left_out': {}, 'bodies': {}, 'seconds': 1, 'root': ''}, **more)


class Opened(unittest.TestCase):
    """The second stage: the file written as a design and opened."""

    def test_a_design_is_exact_only_when_nothing_is_left_out_and_nothing_differs(self):
        known = [{'world': 'a'}]
        self.assertEqual(check_fusion.judged([], known, {}, {}, {}), ('DESIGN EXACT', []))
        # what is placed is right, something is missing: by code, and what was not compared
        result, why = check_fusion.judged([], known, {'occurrence-unlisted': 2, 'body-not-read': 1}, {'no volume': 3}, {'x': 1})
        self.assertEqual(result, 'DESIGN INCOMPLETE')
        self.assertEqual(why[:2], ['1 left out: body-not-read', '2 left out: occurrence-unlisted'])
        self.assertIn('3 placements not compared', why[2])
        self.assertIn('1 placed bodies not compared', why[3])
        # a difference wins over what is left out; no body with a measure alone is no reference
        self.assertEqual(check_fusion.judged(['a: volume 1, expected 2'], known, {'body-not-read': 1}, {}, {})[0], 'DESIGN DIFFERS')
        self.assertEqual(len(check_fusion.judged(['d'] * 30, known, {}, {}, {})[1]), 21)
        self.assertEqual(check_fusion.judged([], [], {}, {'refused': 2}, {})[0], 'NO REFERENCE')

    def test_a_design_over_the_open_limit_is_not_opened_and_neither_right_nor_wrong(self):
        result, why = check_fusion.over_open_limit([], 265)
        self.assertEqual(result, 'NO REFERENCE')
        self.assertIn('265 MB', why[0]); self.assertIn('design-over-open-limit', why[0])
        # what the document itself shows wrong still differs
        self.assertEqual(check_fusion.over_open_limit(['top:1/pin:2: not in the document'], 265), ('DESIGN DIFFERS', ['top:1/pin:2: not in the document']))
        # the report counts it by its code, beside what is left out
        o = opened('NO REFERENCE', why, left_out={'occurrence-not-rigid': 4}, loss_codes={'design-over-open-limit': 1, 'occurrence-not-rigid': 4, 'body-removed': 2})
        self.assertEqual(check_fusion.opened_reasons(o), ['design-over-open-limit', 'occurrence-not-rigid'])
        self.assertEqual(check_fusion.opened_reasons(opened('NO REFERENCE', why, loss_codes={'design-over-open-limit': 1})), ['design-over-open-limit'])

    def test_nothing_placed_is_no_solid_only_when_nothing_is_missing(self):
        self.assertEqual(check_fusion.nothing_placed({}), 'NO SOLID')
        self.assertEqual(check_fusion.nothing_placed({'other-design-unresolved': 4}), 'NO REFERENCE')
        self.assertEqual(check_fusion.left_lines({'body-not-read': 2}, {'wire, spline-surface (VBL_SURF)': 2},
                                                 {'SolidCraft turns faces of the stored solid over': 1}),
                         ['2 left out: body-not-read', '2 bodies not read: wire, spline-surface (VBL_SURF)',
                          '1 bodies not confirmed: SolidCraft turns faces of the stored solid over'])

    def test_the_reasons_name_the_bodies_reasons_in_place_of_their_codes(self):
        o = opened('DESIGN INCOMPLETE', left_out={'body-not-read': 2, 'body-not-confirmed': 1, 'occurrence-unlisted': 3},
                   refused={'spline-surface (VBL_SURF), wire': 2},
                   not_confirmed={'SolidCraft cannot measure the stored solid: error: the body\'s STEP: the operation failed: STEP import: no bodies (solid #1: not imported: pcurves failed on 1 of 9 faces)': 1})
        self.assertEqual(check_fusion.opened_reasons(o),
                         ['body not confirmed: SolidCraft cannot measure the stored solid: pcurves failed',
                          'body not read: spline-surface (VBL_SURF)', 'body not read: wire', 'occurrence-unlisted'])
        # a design that differs is counted by what differs, without its names and numbers
        a = opened('DESIGN DIFFERS', ['top:1/pin:2 (pin): volume 12.5, expected 13'])
        b = opened('DESIGN DIFFERS', ['top:1/bolt:7 (bolt): volume 3.25e3, expected 4'])
        self.assertEqual(check_fusion.opened_reasons(a), check_fusion.opened_reasons(b))
        self.assertEqual(check_fusion.opened_reasons(opened('TIMEOUT', ['no result within 300 s'])), ['no result within 300 s'])
        self.assertEqual(check_fusion.opened_reasons(opened('DESIGN EXACT')), [])

    def test_the_second_stage_is_counted_by_files_apart_from_the_first(self):
        rows = [row('a.f3d', 'SOLIDS', solids=1), row('b.f3z', 'SOLIDS', '1.f3d'), row('b.f3z', 'SOLIDS', '2.f3d', size=700),
                row('c.f3d', 'NO REFERENCE', size=90), row('d.f3d', 'NO SOLID')]
        check_fusion.attach(rows, 'a.f3d', opened('DESIGN EXACT', totals={'bodies': 1, 'bodies_placed': 1, 'occurrences': 0, 'placed': 0, 'components': 1},
                                                  bodies={'measured': 1}), 5000)
        # the row of a file's root design carries it, whatever the order of the rows
        check_fusion.attach(rows, 'b.f3z', opened('DESIGN INCOMPLETE', ['3 left out: occurrence-unlisted'], root='2.f3d', left_out={'occurrence-unlisted': 3},
                                                  totals={'bodies': 4, 'bodies_placed': 9, 'occurrences': 12, 'placed': 9, 'components': 5},
                                                  bodies={'measured': 7, 'placement_only': 2}), 9000)
        check_fusion.attach(rows, 'c.f3d', opened('DESIGN INCOMPLETE', left_out={'occurrence-unlisted': 1, 'body-not-confirmed': 1},
                                                  not_confirmed={'SolidCraft turns faces of the stored solid over': 1}), 2000)
        check_fusion.attach(rows, 'd.f3d', opened('NO SOLID', loss_codes={'occurrence-removed': 3, 'body-removed': 2, 'body-no-solid': 1}), 100)
        check_fusion.attach(rows, 'e.f3z', opened('ERROR', ['no end record']), 50)      # a file without a row of the first stage
        self.assertEqual([check_fusion.key(r) for r in rows if r.get('opened')], ['a.f3d', 'b.f3z!2.f3d', 'c.f3d', 'd.f3d', 'e.f3z'])
        self.assertEqual(check_fusion.opened_summary(rows),
                         'Fusion files opened as designs: 5 files: 1 DESIGN EXACT, 2 DESIGN INCOMPLETE, 1 NO SOLID, 1 ERROR')
        # the first stage's numbers stay its own
        self.assertEqual(check_fusion.summary(rows[:5], 4), 'Fusion designs (.f3d, .f3z): 5 designs in 4 files: 3 SOLIDS, 1 NO REFERENCE, 1 NO SOLID')
        found = [(why, n, r['file']) for why, n, r in check_fusion.opened_blockers(rows)]
        self.assertEqual(found, [('occurrence-unlisted', 2, 'c.f3d'), ('body not confirmed: SolidCraft turns faces of the stored solid over', 1, 'c.f3d'),
                                 ('no end record', 1, 'e.f3z')])
        text = check_fusion.markdown(rows, 5, None, '')
        self.assertIn('## Opened as designs', text)
        self.assertIn('5 bodies in 10 places and 9 of 12 occurrences placed, in 6 components; 8 placed bodies measured in the design, 2 checked by their placement only', text)
        self.assertIn('| occurrence-unlisted | 2 | 4 |', text)
        self.assertIn('| occurrence-unlisted | 2 | `c.f3d` (1 KB) |', text)
        self.assertIn('- `b.f3z`: 3 left out: occurrence-unlisted', text)
        # what the timeline removed is counted apart, and is no loss
        self.assertIn('### What the timeline removed', text)
        self.assertIn('| occurrence-removed | 1 | 3 |', text)
        self.assertIn('| body-removed | 1 | 2 |', text)
        self.assertNotIn('| body-no-solid | 1 | 1 |', text)
        # a second run puts the new result in the place of the old one
        check_fusion.attach(rows, 'b.f3z', opened('DESIGN EXACT', root='1.f3d'), 9000)
        self.assertEqual([check_fusion.key(r) for r in rows if r['file'] == 'b.f3z' and r.get('opened')], ['b.f3z!1.f3d'])
        self.assertNotIn('## Opened as designs', check_fusion.markdown([row('a.f3d', 'SOLIDS')], 1, None, ''))


def expected(volume, center, definition='B', path='1'):
    side = volume ** (1 / 3)
    box = [[c - side / 2 for c in center], [c + side / 2 for c in center]]
    return {'world': definition, 'definition': definition, 'path': path, 'part': 0, 'volume': volume, 'area': 6 * side * side, 'center': list(center),
            'box': box, 'axis_turn': True, 'wide': None}


def body(e, name='x', **change):
    """The body `e` as SolidCraft measures it in a design."""
    return dict({'name': name, 'volume': e['volume'], 'area': e['area'], 'center': list(e['center']), 'bbox': [list(e['box'][0]), list(e['box'][1])], 'error': None}, **change)


def told(placed, left_out=None, first=None):
    items = [{'code': first}] * bool(first) + [{'code': 'exact-solids'}] + [{'code': c} for c in left_out or {}]
    return {'summary': 's', 'items': items,
            'details': {'totals': {'bodies_placed': placed, 'left_out': left_out or {}, 'step_bytes': 4e6}, 'check': {'designs_staged': 1}, 'memory_mib': 20.0}}


class Plugin(unittest.TestCase):
    """The third stage: what the plugin's design is called, from its report and its bodies."""
    cube = [expected(1000.0, (0, 0, 0)), expected(1000.0, (50, 0, 0), path='2'), expected(8000.0, (0, 90, 0), 'C', '3')]

    def test_bodies_are_told_by_what_they_are_and_where_they_stand(self):
        # the names say nothing: the plugin's design numbers its bodies by what it places
        measured = [body(self.cube[2], 'B'), body(self.cube[1], 'B (2)'), body(self.cube[0], 'zzz')]
        p = check_fusion.plugin_judged(told(3), 3, measured, self.cube)
        self.assertEqual((p['result'], p['differences']), ('PLUGIN EXACT', []))
        self.assertEqual(p['bodies'], {'reported': 3, 'in_design': 3, 'expected': 3, 'equal': 3, 'not_compared': 0})
        self.assertNotIn('less', p)
        # each expected body is one body of the design: two at one place are one too many
        twice = [body(self.cube[0]), body(self.cube[0]), body(self.cube[2])]
        p = check_fusion.plugin_judged(told(3), 3, twice, self.cube)
        self.assertEqual(p['result'], 'PLUGIN DIFFERS')
        self.assertIn('1 bodies of the design are no body the command line places', p['differences'][0])
        # a body moved or changed is no body the command line places
        for change in ({'center': [0, 0, 0.5]}, {'volume': 1001.0}):
            p = check_fusion.plugin_judged(told(3), 3, [body(self.cube[0], **change), body(self.cube[1]), body(self.cube[2])], self.cube)
            self.assertEqual(p['result'], 'PLUGIN DIFFERS', change)

    def test_a_body_not_healed_yet_is_judged_as_the_saved_design_holds_it(self):
        # `Motorcycle Suspension Linkage.f3d` (SolidCraft 0.62.0): the importing process measured
        # `Flip Chip (2)` before its heal, area 1.4e-6 off the command line's healed one
        cube = self.cube
        first = [body(cube[0], 'a', area=cube[0]['area'] * (1 + 1.4e-6)), body(cube[1], 'b'), body(cube[2], 'c')]
        again = [body(cube[0], 'a'), body(cube[1], 'b'), body(cube[2], 'c')]
        p = check_fusion.plugin_judged_again(told(3), first, None, cube)
        self.assertEqual((p['result'], p['bodies'].get('strange')), ('PLUGIN DIFFERS', 1))
        p = check_fusion.plugin_judged_again(told(3), first, again, cube)
        self.assertEqual((p['result'], p['differences'], p['bodies'].get('healed')), ('PLUGIN EXACT', [], 1))
        md = '\n'.join(check_fusion.plugin_markdown([{'file': 'a.f3d', 'design': '', 'bytes': 1, 'opened': {'result': 'DESIGN EXACT', 'plugin': p}}]))
        self.assertIn('### Bodies compared as the saved design holds them (1 files)', md)
        self.assertIn('- `a.f3d`: 1 bodies', md)
        # a design that needs no second look does not get one
        p = check_fusion.plugin_judged_again(told(3), again, first, cube)
        self.assertEqual((p['result'], 'healed' in p['bodies']), ('PLUGIN EXACT', False))
        # a body that is wrong stays wrong: still none of the command line's when opened,
        for wrong in ([body(cube[0], 'a', volume=1001.0)] + again[1:], first):
            p = check_fusion.plugin_judged_again(told(3), first, wrong, cube)
            self.assertEqual(p['result'], 'PLUGIN DIFFERS')
            self.assertIn('saved and opened, 1 of them still are none', p['differences'])
        # and a saved design of other bodies says nothing of the imported one
        for other in (again[:2], [body(cube[0], 'z')] + again[1:]):
            p = check_fusion.plugin_judged_again(told(3), first, other, cube)
            self.assertEqual(p['result'], 'PLUGIN DIFFERS')
            self.assertIn('other bodies', p['differences'][1])

    def test_a_surface_body_is_no_solid_and_must_be_one_the_report_counts(self):
        measured = [dict(body(c), closed=True) for c in self.cube] + [{'name': 'Form1', 'volume': None, 'area': 9.0, 'center': None, 'bbox': None, 'closed': False}]
        say = told(len(self.cube))
        p = check_fusion.plugin_judged(say, len(measured), measured, self.cube)
        self.assertEqual((p['result'], p['differences']), ('PLUGIN DIFFERS', ['1 surface bodies in the design, the report says 0']))
        say['details']['totals']['surfaces_placed'] = 1
        p = check_fusion.plugin_judged(say, len(measured), measured, self.cube)
        self.assertEqual((p['result'], p['bodies']['in_design'], p['bodies']['surfaces']), ('PLUGIN EXACT', len(self.cube), 1))
        p = check_fusion.plugin_judged(say, len(self.cube), measured[:-1], self.cube)
        self.assertEqual(p['result'], 'PLUGIN DIFFERS')

    def test_bodies_a_join_took_in_are_counted_apart_and_change_no_verdict(self):
        measured = [body(c) for c in self.cube]
        say = told(len(self.cube))
        before = check_fusion.plugin_judged(say, len(self.cube), measured, self.cube)
        say['details'].setdefault('loss', {})['body-joined-kept'] = 2
        p = check_fusion.plugin_judged(say, len(self.cube), measured, self.cube)
        self.assertEqual((p['result'], p['differences'], p['joined']), (before['result'], before['differences'], 2))
        self.assertNotIn('joined', before)
        about = {'outcome': 'history', 'checked': True, 'used_up': 3, 'components': []}
        rows = [{'file': 'a.f3d', 'design': '', 'bytes': 1, 'opened': {'result': 'DESIGN EXACT', 'loss_codes': {'body-joined-kept': 2, 'body-used-up': 9}, 'plugin': p}},
                {'file': 'b.f3d', 'design': '', 'bytes': 1, 'opened': {'result': 'DESIGN EXACT', 'history': check_fusion.history_of(about)}}]
        md = check_fusion.joined_markdown(rows)
        self.assertIn('| Command line | 1 | 2 | 1 | 3 |', md)
        self.assertIn('| Plugin | 1 | 2 | 0 | 0 |', md)
        self.assertIn('- `a.f3d`: 2', md)
        self.assertIn('- `b.f3d`: 3', md)
        self.assertEqual(check_fusion.joined_markdown([{'file': 'c.f3d', 'design': ''}]), [])

    def test_a_body_one_route_proves_surplus_and_the_other_names_is_no_difference(self):
        # `EnderWire-Open-Initial.f3z`: the command line holds the history of `Test Plate`, the plugin its solids
        cube = [dict(e, component_id=7) for e in self.cube]
        all3 = [body(cube[0], 'P (a:1/P:1)'), body(cube[1], 'P (2) (a:1/P:1)'), body(cube[2], 'P (3) (a:1/P:1)')]
        say = told(3)
        say['details']['bodies_joined'] = [{'name': 'P (2)', 'component_id': 7}]
        judge = lambda say, bodies, expected, proved=(): check_fusion.plugin_judged(say, len(bodies), bodies, expected, None, proved)
        p = judge(say, all3, [cube[0], cube[2]], {7})
        self.assertEqual((p['result'], p['differences'], p['bodies']['joined_one_route']), ('PLUGIN EXACT', [], 1))
        md = '\n'.join(check_fusion.joined_markdown([{'file': 'a.f3d', 'design': '', 'bytes': 1, 'opened': {'result': 'DESIGN EXACT', 'plugin': p}}]))
        self.assertIn('`a.f3d` 1', md)
        # not proved on the command line, or a body the plugin does not name: a difference
        self.assertEqual(judge(say, all3, [cube[0], cube[2]], {8})['result'], 'PLUGIN DIFFERS')
        for other in ([cube[1], cube[2]], [cube[0], cube[1]]):
            self.assertEqual(judge(say, all3, other, {7})['result'], 'PLUGIN DIFFERS')
        # the other way round: the plugin's history proves it, the command line keeps it
        say = told(2)
        say['details']['history'] = {'outcome': 'history', 'checked': True, 'components': [{'component': 7, 'outcome': 'history', 'checked': True, 'used_up': 1}]}
        two, kept = [all3[0], all3[2]], [cube[0], dict(cube[1], joined=True), cube[2]]
        self.assertEqual(judge(say, two, kept)['result'], 'PLUGIN EXACT')
        self.assertEqual(judge(say, two, cube)['result'], 'PLUGIN DIFFERS')

    def test_what_the_plugin_leaves_out_is_named_and_counted_against_the_command_line(self):
        measured = [body(self.cube[0]), body(self.cube[1])]
        p = check_fusion.plugin_judged(told(2, {'body-not-confirmed': 1, 'body-not-read': 2}), 2, measured, self.cube, {'body-not-read': 2})
        self.assertEqual(p['result'], 'PLUGIN INCOMPLETE')
        self.assertEqual(p['differences'], ['1 left out: body-not-confirmed', '2 left out: body-not-read'])
        # less than the command line: by the reasons the command line does not have
        self.assertEqual(p['less'], {'bodies': 1, 'why': {'body-not-confirmed': 1}})
        # as much as the command line: incomplete, but nothing less
        p = check_fusion.plugin_judged(told(3, {'body-not-read': 2}), 3, [body(e) for e in self.cube], self.cube, {'body-not-read': 2})
        self.assertEqual(p['result'], 'PLUGIN INCOMPLETE')
        self.assertNotIn('less', p)
        # a body missing that the report does not name is never incomplete
        p = check_fusion.plugin_judged(told(2), 2, measured, self.cube)
        self.assertEqual(p['result'], 'PLUGIN DIFFERS')
        self.assertIn('the report names nothing left out', p['differences'][0])
        # another number of bodies than the report says
        p = check_fusion.plugin_judged(told(3), 2, measured, self.cube)
        self.assertEqual((p['result'], p['differences']), ('PLUGIN DIFFERS', ['2 bodies in the design, the report says 3 placed']))

    def test_a_body_of_several_pieces_is_counted_as_the_bodies_the_design_shows(self):
        # one body of two separate pieces and one of one: three bodies in SolidCraft, which the report says
        pieces = told(2)
        pieces['details']['totals']['solids_placed'] = 3
        p = check_fusion.plugin_judged(pieces, 3, [body(e) for e in self.cube], self.cube)
        self.assertEqual((p['result'], p['differences']), ('PLUGIN EXACT', []))
        self.assertEqual(p['bodies']['reported'], 3)
        # a report that says another number than the design shows differs
        p = check_fusion.plugin_judged(pieces, 2, [body(e) for e in self.cube[:2]], self.cube)
        self.assertEqual((p['result'], p['differences']), ('PLUGIN DIFFERS', ['2 bodies in the design, the report says 3 placed']))

    def test_an_unchecked_design_is_its_own_verdict_and_must_say_so_first(self):
        measured = [body(e) for e in self.cube]
        p = check_fusion.plugin_judged(told(3, first='solids-unchecked'), 3, measured, self.cube)
        self.assertEqual(p['result'], 'PLUGIN UNCHECKED')
        late = told(3)
        late['items'].append({'code': 'solids-unchecked'})
        self.assertEqual(check_fusion.plugin_judged(late, 3, measured, self.cube)['result'], 'PLUGIN DIFFERS')
        # unchecked bodies that are wrong differ all the same
        p = check_fusion.plugin_judged(told(3, first='solids-unchecked'), 3, [body(self.cube[0], volume=5.0)] + measured[1:], self.cube)
        self.assertEqual(p['result'], 'PLUGIN DIFFERS')

    def test_nothing_placed_nothing_to_compare_and_bodies_without_a_volume(self):
        self.assertEqual(check_fusion.plugin_judged(told(0), 0, [], [])['result'], 'NO SOLID')
        self.assertEqual(check_fusion.plugin_judged(told(0, {'blob-unread': 1}), 0, [], self.cube)['result'], 'NO REFERENCE')
        p = check_fusion.plugin_judged(told(3), 3, [body(e) for e in self.cube], None)
        self.assertEqual((p['result'], p['differences'][0]), ('NO REFERENCE', 'no body compared: the command line gave none to compare with'))
        # a body SolidCraft gives no volume for where it stands is not compared, and is no body less
        blind = [body(self.cube[0]), body(self.cube[1]), body(self.cube[2], volume=None, error='no volume')]
        p = check_fusion.plugin_judged(told(3), 3, blind, self.cube)
        self.assertEqual(p['result'], 'PLUGIN INCOMPLETE')
        self.assertEqual(p['bodies']['not_compared'], 1)
        self.assertNotIn('less', p)

    def test_a_body_built_by_a_checked_history_is_held_to_the_rule_that_kept_the_history(self):
        # `wheel_aligment_arm_left_20mm_offset.f3d`: SolidCraft builds the fillets as other faces, the area is 3e-6 off
        cube = [dict(self.cube[0], component_id=2), dict(self.cube[1], component_id=3), dict(self.cube[2], component_id=3)]
        def history(checked=True, **more):
            t = told(3)
            t['details']['history'] = {'outcome': 'partly', 'checked': checked, 'components': [
                dict({'name': 'a', 'component': 2, 'outcome': 'history', 'checked': checked}, **more),
                {'name': 'b', 'component': 3, 'outcome': 'solids', 'checked': False, 'reason': 'feature-kind'}]}
            return t
        off = lambda e, by: body(e, area=e['area'] * (1 + by))
        p = check_fusion.plugin_judged(history(), 3, [off(cube[0], 3e-6), body(cube[1]), body(cube[2])], cube)
        self.assertEqual((p['result'], p['bodies']['equal'], p['bodies']['by_history']), ('PLUGIN EXACT', 3, 1))
        # beyond that rule it is another body
        p = check_fusion.plugin_judged(history(), 3, [off(cube[0], 2e-5), body(cube[1]), body(cube[2])], cube)
        self.assertEqual((p['result'], p['bodies']['equal']), ('PLUGIN DIFFERS', 2))
        # a body of a component that keeps its solids is the stored solid itself
        p = check_fusion.plugin_judged(history(), 3, [body(cube[0]), body(cube[1]), off(cube[2], 3e-6)], cube)
        self.assertEqual((p['result'], p['bodies']['by_history']), ('PLUGIN DIFFERS', 1))
        # and so is every body while the report does not say the history was checked, or says why it is not the stored solids
        for told_ in (history(checked=False), history(reason='history-differs'), told(3)):
            p = check_fusion.plugin_judged(told_, 3, [off(cube[0], 3e-6), body(cube[1]), body(cube[2])], cube)
            self.assertEqual(p['result'], 'PLUGIN DIFFERS')

    def test_a_body_within_its_solids_tolerance_is_equal_and_counted(self):
        loose = dict(self.cube[0], wide={'volume': 5.0, 'area': 5.0, 'com': 0.5, 'box': 0.5})
        p = check_fusion.plugin_judged(told(1), 1, [body(loose, volume=1003.0)], [loose])
        self.assertEqual(p['result'], 'PLUGIN EXACT')
        self.assertEqual(p['bodies']['within_tolerance'], 1)

    def test_the_report_puts_the_plugin_beside_the_command_line(self):
        rows = [row('a.f3d', 'SOLIDS'), row('b.f3z', 'SOLIDS'), row('c.f3d', 'SOLIDS'), row('d.f3d', 'SOLIDS')]
        results = {
            'a.f3d': ('DESIGN EXACT', check_fusion.plugin_judged(told(3), 3, [body(e) for e in self.cube], self.cube)),
            'b.f3z': ('DESIGN EXACT', check_fusion.plugin_judged(told(2, {'body-not-confirmed': 1}), 2, [body(e) for e in self.cube[:2]], self.cube)),
            'c.f3d': ('DESIGN INCOMPLETE', {'result': 'REFUSED', 'differences': ['c.f3d cannot be read'], 'left_out': {}, 'bodies': {}}),
            'd.f3d': ('DESIGN DIFFERS', {'result': 'PLUGIN DIFFERS', 'differences': ['1 bodies of the design are no body'], 'left_out': {}, 'bodies': {}})}
        for file, (line, plugin) in results.items():
            check_fusion.attach(rows, file, dict(opened(line), plugin=plugin), 5_000_000)
        self.assertEqual(check_fusion.plugin_summary(rows), 'Fusion files through the plugin: 4 files: 1 PLUGIN EXACT, 1 PLUGIN INCOMPLETE, 1 PLUGIN DIFFERS, 1 REFUSED')
        text = check_fusion.markdown(rows, 4, None, '')
        self.assertIn('## Through the plugin', text)
        self.assertIn('| DESIGN EXACT | PLUGIN EXACT | 1 |', text)
        self.assertIn('| DESIGN EXACT | PLUGIN INCOMPLETE | 1 |', text)
        self.assertIn('| DESIGN INCOMPLETE | REFUSED | 1 |', text)
        self.assertIn('Memory of the plugin at its end: median 20 MiB, most 20 MiB.', text)
        # where the plugin gives less, with the reason; a design that differs on the command line too is not one of them
        self.assertIn('### Files where the plugin gives less than the command line (2)', text)
        self.assertIn('- `b.f3z` (5 MB file, 4 MB of STEP placed): 1 bodies fewer: 1 body-not-confirmed', text)
        self.assertIn('- `c.f3d` (5 MB file): REFUSED: c.f3d cannot be read', text)
        # the command line's stages keep their numbers
        self.assertIn('Fusion files opened as designs: 4 files: 2 DESIGN EXACT, 1 DESIGN INCOMPLETE, 1 DESIGN DIFFERS', text)
        self.assertNotIn('## Through the plugin', check_fusion.markdown([row('a.f3d', 'SOLIDS')], 1, None, ''))


class History(unittest.TestCase):
    """The history is counted apart and changes no verdict."""

    def test_a_file_is_history_only_when_checked_and_the_reasons_are_counted(self):
        yes = {'outcome': 'history', 'checked': True, 'sketches': 2, 'extrudes': 3, 'params': 1, 'loss': [{'code': 'sketch-fixed'}]}
        kinds = {'outcome': 'solids', 'checked': False, 'reason': 'feature-kind', 'what': 'Fillet, Hole', 'message': 'm'}
        differs = {'outcome': 'solids', 'checked': True, 'reason': 'history-differs', 'what': 'volume', 'message': 'm'}
        kept = {'outcome': 'history', 'checked': True, 'reason': 'history-differs', 'what': 'volume'}     # the option `content` = `history`
        self.assertEqual([check_fusion.is_history(h) for h in (yes, kinds, differs, kept, None)], [True, False, False, False, False])
        self.assertNotIn('loss', check_fusion.history_of(yes))
        self.assertEqual(check_fusion.history_reasons(kinds), ['feature kind: Fillet', 'feature kind: Hole'])
        self.assertEqual(check_fusion.history_reasons(differs), ['history-differs: volume'])
        rows = [row(f, 'SOLIDS') for f in ('a.f3d', 'b.f3d', 'c.f3d', 'd.f3d', 'e.f3d')]
        for r, h, p, size in zip(rows, (yes, kinds, differs, dict(kinds, what='Hole')), (yes, kinds, yes, None), (4000, 3000, 2000, 1000)):
            o = opened('DESIGN EXACT', history=check_fusion.history_of(h))
            if p: o['plugin'] = {'result': 'PLUGIN EXACT', 'differences': [], 'left_out': {}, 'bodies': {}, 'history': check_fusion.history_of(p)}
            check_fusion.attach(rows, r['file'], o, size)
        check_fusion.attach(rows, 'e.f3d', opened('ERROR'), 500)                # no report: not counted
        self.assertEqual(check_fusion.history_summary(rows), 'Fusion files with their feature history: 4 files: 1 as checked history, '
                         '0 with the checked history of some components, 3 as exact solids (1 of their 4 components with solid bodies hold their history); '
                         'through the plugin: 3 files: 2 as checked history, 0 with the checked history of some components, 1 as exact solids '
                         '(2 of their 3 components with solid bodies hold their history)')
        self.assertEqual([(why, n, r['file']) for why, n, r in check_fusion.history_blockers(rows)],
                         [('feature kind: Hole', 2, 'd.f3d'), ('feature kind: Fillet', 1, 'b.f3d'), ('history-differs: volume', 1, 'c.f3d')])
        text = check_fusion.markdown(rows, 5, None, '')
        self.assertIn('### What blocks the most designs (history)', text)
        self.assertIn('| feature kind: Hole | 2 | `d.f3d` (0 KB) |', text)
        self.assertIn('- `a.f3d`: 2 sketches, 3 extrudes, 0 revolves, 0 sweeps, 0 pipes, 0 lofts, 0 boxes and cylinders, 0 fillets, 0 chamfers, 0 holes, 0 Combines, 1 parameters', text)
        self.assertIn('- `c.f3d`: command line exact solids (history-differs: volume), plugin history', text)
        # the stages keep their numbers
        self.assertIn('Fusion files opened as designs: 5 files: 4 DESIGN EXACT, 1 ERROR', text)
        self.assertNotIn('## Feature history', check_fusion.markdown([row('a.f3d', 'SOLIDS')], 1, None, ''))

    def test_a_history_within_the_stored_solids_tolerance_is_named_apart(self):
        exact = {'name': 'a', 'outcome': 'history', 'checked': True}
        near = {'name': 'b', 'outcome': 'history', 'checked': True, 'within_tolerance': 2, 'tolerance_mm': 0.0034}
        kept = dict(near, name='c', reason='history-differs', message='m')        # by the option: not checked history
        h = check_fusion.history_of({'outcome': 'partly', 'checked': True, 'components': [exact, near, kept]})
        self.assertEqual([c['name'] for c in check_fusion.within_components(h)], ['b'])
        self.assertEqual(check_fusion.within_components(None), [])
        rows = [row('a.f3d', 'SOLIDS'), row('b.f3d', 'SOLIDS')]
        check_fusion.attach(rows, 'a.f3d', opened('DESIGN EXACT', history=h), 1000)
        check_fusion.attach(rows, 'b.f3d', opened('DESIGN EXACT', history=check_fusion.history_of({'outcome': 'history', 'checked': True, 'components': [exact]})), 1000)
        self.assertIn('; 1 of these components (in 1 files) equal a stored solid only within its tolerance, not exactly', check_fusion.history_summary(rows))
        text = check_fusion.markdown(rows, 2, None, '')
        self.assertIn('### Files whose history equals a stored solid only within its tolerance (1)', text)
        self.assertIn('- `a.f3d`: b (2 solids, at most 0.0034 mm)', text)

    def test_components_of_base_features_only_are_counted_apart(self):
        part = {'name': 'a', 'outcome': 'history', 'checked': True}
        base = {'name': 'b', 'outcome': 'base', 'checked': False, 'reason': 'base-features-only', 'message': 'm'}
        solid = {'name': 'c', 'outcome': 'solids', 'checked': False, 'reason': 'feature-kind', 'what': 'Hole', 'message': 'm'}
        whole = {'outcome': 'history', 'checked': True, 'components': [part, base]}
        some = {'outcome': 'partly', 'checked': True, 'reason': 'feature-kind', 'what': 'Hole', 'message': 'm', 'components': [part, base, solid]}
        only = {'outcome': 'solids', 'checked': False, 'reason': 'base-features-only', 'message': 'm', 'components': [base]}
        self.assertEqual([(check_fusion.is_history(h), check_fusion.is_partly(h), check_fusion.history_components(h), check_fusion.base_components(h)) for h in (whole, some, only)],
                         [(True, False, (1, 1), 1), (False, True, (2, 1), 1), (False, False, (0, 0), 1)])
        self.assertEqual([check_fusion.history_reasons(h) for h in (some, only)], [['feature kind: Hole'], []])
        rows = [row(f, 'SOLIDS') for f in ('a.f3z', 'b.f3z', 'c.f3d')]
        for r, h in zip(rows, (whole, some, only)):
            check_fusion.attach(rows, r['file'], opened('DESIGN EXACT', history=check_fusion.history_of(h)), 1000)
        self.assertEqual(check_fusion.history_counts(rows), (3, 1, 1, 3, 2, 1, 3, 0, 0))
        self.assertEqual([why for why, _, _ in check_fusion.history_blockers(rows)], ['feature kind: Hole'])
        self.assertIn('(2 of their 3 components with solid bodies hold their history); 3 more components are of base features only '
                      'and have no history to import (1 files are nothing else)', check_fusion.history_summary(rows))

    def test_a_layer_of_a_pcb_layout_is_no_history_kept_and_none_lost(self):
        layer = {'name': '1-copper', 'outcome': 'base', 'checked': False, 'reason': 'pcb-layers-only', 'message': 'm'}
        only = {'outcome': 'solids', 'checked': False, 'reason': 'pcb-layers-only', 'message': 'm', 'components': [layer]}
        self.assertEqual((check_fusion.is_base(only), check_fusion.is_history(only), check_fusion.history_components(only), check_fusion.base_components(only)), (True, False, (0, 0), 1))

    def test_components_of_forms_only_are_counted_as_those_of_base_features_only(self):
        part = {'name': 'a', 'outcome': 'history', 'checked': True}
        forms = {'name': 'f', 'outcome': 'base', 'checked': False, 'reason': 'forms-only', 'message': 'm'}
        solid = {'name': 'c', 'outcome': 'solids', 'checked': False, 'reason': 'feature-kind', 'what': 'Hole', 'message': 'm'}
        whole = {'outcome': 'history', 'checked': True, 'components': [part, forms]}
        some = {'outcome': 'partly', 'checked': True, 'reason': 'feature-kind', 'what': 'Hole', 'message': 'm', 'components': [part, forms, solid]}
        only = {'outcome': 'solids', 'checked': False, 'reason': 'forms-only', 'message': 'm', 'components': [forms]}
        # no history kept and none lost: not a file with its history, not a reason
        self.assertEqual([(check_fusion.is_base(h), check_fusion.is_history(h), check_fusion.is_partly(h), check_fusion.history_components(h), check_fusion.base_components(h)) for h in (whole, some, only)],
                         [(False, True, False, (1, 1), 1), (False, False, True, (2, 1), 1), (True, False, False, (0, 0), 1)])
        self.assertEqual([check_fusion.history_reasons(h) for h in (some, only)], [['feature kind: Hole'], []])
        rows = [row(f, 'SOLIDS') for f in ('a.f3z', 'b.f3z', 'c.f3d')]
        for r, h in zip(rows, (whole, some, only)):
            check_fusion.attach(rows, r['file'], opened('DESIGN EXACT', history=check_fusion.history_of(h)), 1000)
        self.assertEqual(check_fusion.history_counts(rows), (3, 1, 1, 3, 2, 1, 3, 0, 0))
        self.assertEqual([why for why, _, _ in check_fusion.history_blockers(rows)], ['feature kind: Hole'])

    def test_components_of_designs_without_history_are_counted_apart(self):
        part = {'name': 'a', 'outcome': 'history', 'checked': True}
        none = {'name': 'n', 'outcome': 'no-history', 'checked': False, 'reason': 'no-history', 'message': 'm'}
        base = {'name': 'b', 'outcome': 'base', 'checked': False, 'reason': 'base-features-only', 'message': 'm'}
        solid = {'name': 'c', 'outcome': 'solids', 'checked': False, 'reason': 'feature-kind', 'what': 'Hole', 'message': 'm'}
        whole = {'outcome': 'history', 'checked': True, 'components': [part, none]}
        some = {'outcome': 'solids', 'checked': False, 'reason': 'feature-kind', 'what': 'Hole', 'message': 'm', 'components': [none, base, solid]}
        only = {'outcome': 'solids', 'checked': False, 'reason': 'no-history', 'message': 'm', 'components': [none, none]}
        empty = {'outcome': 'solids', 'checked': False, 'reason': 'no-history', 'message': 'm', 'components': []}
        self.assertEqual([(check_fusion.is_history(h), check_fusion.is_partly(h), check_fusion.history_components(h), check_fusion.none_components(h)) for h in (whole, some, only)],
                         [(True, False, (1, 1), 1), (False, False, (1, 0), 1), (False, False, (0, 0), 2)])
        self.assertEqual([check_fusion.history_reasons(check_fusion.history_of(h)) for h in (some, only, empty)], [['feature kind: Hole'], [], []])
        rows = [row(f, 'SOLIDS') for f in ('a.f3z', 'b.f3z', 'c.f3d', 'd.f3d')]
        for r, h in zip(rows, (whole, some, only, empty)):
            check_fusion.attach(rows, r['file'], opened('DESIGN EXACT', history=check_fusion.history_of(h)), 1000)
        self.assertEqual(check_fusion.history_counts(rows), (4, 1, 0, 2, 1, 0, 1, 2, 5))
        self.assertEqual([why for why, _, _ in check_fusion.history_blockers(rows)], ['feature kind: Hole'])
        self.assertIn('; 1 more components are of base features only and have no history to import (0 files are nothing else)'
                      '; 5 more components are in designs that store no history (2 files are nothing else)', check_fusion.history_summary(rows))

    def test_a_file_of_several_components_is_counted_by_its_components(self):
        part = lambda name, **more: dict({'name': name, 'outcome': 'history', 'checked': True}, **more)
        solid = lambda name, reason, what='': dict({'name': name, 'outcome': 'solids', 'checked': False, 'reason': reason, 'what': what, 'message': 'm'})
        whole = {'outcome': 'history', 'checked': True, 'sketches': 2, 'extrudes': 2, 'params': 0, 'components': [part('a'), part('b')]}
        some = {'outcome': 'partly', 'checked': True, 'reason': 'feature-kind', 'what': 'Fillet', 'message': 'm', 'sketches': 1, 'extrudes': 1,
                'components': [solid('top', 'feature-kind', 'Fillet'), part('a'), solid('b', 'feature-kind', 'Fillet, Hole'), solid('c', 'solids-left-out')]}
        none = {'outcome': 'solids', 'checked': False, 'reason': 'several-components', 'message': 'm', 'components': [solid('a', 'several-components'), solid('b', 'several-components')]}
        self.assertEqual([(check_fusion.is_history(h), check_fusion.is_partly(h), check_fusion.history_components(h)) for h in (whole, some, none)],
                         [(True, False, (2, 2)), (False, True, (4, 1)), (False, False, (2, 0))])
        self.assertEqual(check_fusion.history_reasons(some), ['feature kind: Fillet', 'feature kind: Hole', 'solids-left-out'])
        self.assertEqual(check_fusion.history_of(some)['components'][1], {'name': 'a', 'outcome': 'history', 'checked': True})
        rows = [row(f, 'SOLIDS') for f in ('a.f3z', 'b.f3z', 'c.f3z')]
        for r, h, p in zip(rows, (whole, some, none), (whole, none, none)):
            o = opened('DESIGN EXACT', history=check_fusion.history_of(h))
            o['plugin'] = {'result': 'PLUGIN EXACT', 'differences': [], 'left_out': {}, 'bodies': {}, 'history': check_fusion.history_of(p)}
            check_fusion.attach(rows, r['file'], o, 1000)
        self.assertEqual(check_fusion.history_counts(rows), (3, 1, 1, 8, 3, 0, 0, 0, 0))
        text = check_fusion.markdown(rows, 3, None, '')
        self.assertIn('3 files: 1 as checked history, 1 with the checked history of some components, 1 as exact solids (3 of their 8 components with solid bodies hold their history)', text)
        self.assertIn('| several-components | 1 | `c.f3z` (0 KB) |', text)
        self.assertIn('- `b.f3z`: 1 of 4 components; the others: feature kind: Fillet; feature kind: Hole; solids-left-out', text)
        self.assertIn('- `b.f3z`: command line history of 1 of 4 components (the others: feature kind: Fillet; feature kind: Hole; solids-left-out), plugin exact solids (several-components)', text)


SOLIDS = {'designs': [{'result': 'SOLIDS', 'reasons': [], 'solids': 1, 'others': 0, 'blobs': [], 'blobs_in_file': 1}]}
KILLED = "no result: SolidCraft's process was ended by signal 9 (out of memory at the run's cap?)"


@unittest.skipIf(os.name == 'nt', 'the stand-ins are shell scripts')
class Ended(unittest.TestCase):
    """A process ended by a signal gave no answer, at every stage: TIMEOUT with words that say so,
    no answer kept, and --only-timeouts asks it again."""
    def setUp(self):
        from test_check import killer
        self.tmp = tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        t = self.tmp.name
        self.bin = os.path.join(t, 'bin'); killer(self.bin)
        path = os.environ['PATH']; os.environ['PATH'] = self.bin + os.pathsep + path
        self.addCleanup(lambda: os.environ.update(PATH=path))
        self.cache = os.path.join(t, 'cache'); os.makedirs(self.cache)
        self.files = os.path.join(t, 'files'); os.makedirs(self.files)
        self.design = os.path.join(self.files, 'big.f3d'); open(self.design, 'wb').close()
        self.calls = os.path.join(t, 'calls')

    def importer(self, check, opened):
        """A stand-in for `autodesk2sc`: `check` and `opened` are the shell lines of the first and
        the second stage (each call listed in `calls`)."""
        path = os.path.join(self.tmp.name, 'autodesk2sc')
        with open(path, 'w') as f:
            f.write('#!/bin/sh\necho "$@" >> %s\ncase "$2" in --check) %s;; -o) %s;; esac\n' % (self.calls, check, opened))
        os.chmod(path, stat.S_IRWXU)
        old = os.environ.get('AUTODESK2SC'); os.environ['AUTODESK2SC'] = path
        self.addCleanup(lambda: os.environ.pop('AUTODESK2SC') if old is None else os.environ.update(AUTODESK2SC=old))

    def kept(self):
        return [f for _d, _s, fs in os.walk(self.cache) for f in fs if not f.endswith('.timeout')]

    def run_check(self, *more):
        out = os.path.join(self.tmp.name, 'out')
        with unittest.mock.patch.object(check_fusion.check, 'answers_folder', return_value=self.cache), contextlib.redirect_stdout(io.StringIO()):
            check_fusion.main([self.files, '--out', out, '--jobs', '1', '--timeout', '60'] + list(more))
        with open(os.path.join(out, 'check-fusion.json')) as f: rows = json.load(f)['designs']
        with open(os.path.join(out, 'check-fusion.md')) as f: return rows, f.read()

    def called(self):
        if not os.path.exists(self.calls): return []
        with open(self.calls) as f: calls = [l.split()[1] for l in f]
        os.remove(self.calls)
        return calls

    def test_the_solids_of_a_design(self):
        self.importer('kill -9 $$', 'exit 1')
        rows, md = self.run_check('--no-design')
        self.assertEqual((rows[0]['result'], rows[0]['reasons']), ('TIMEOUT', ["no result: the importer's process was ended by signal 9 (out of memory at the run's cap?)"]))
        self.assertIn('1 TIMEOUT (1 of them a process ended by a signal, 0 out of time)', md)
        self.assertEqual(self.kept(), [])
        self.assertEqual(self.called(), ['--check'])
        rows, _ = self.run_check('--no-design', '--only-timeouts')
        self.assertEqual(self.called(), ['--check'])                          # asked again
        # the importer's own words when its solidcraft-cli was ended (exit status 5)
        self.importer('echo "%s" >&2; exit 5' % KILLED, 'exit 1')
        rows, _ = self.run_check('--no-design', '--only-timeouts')
        self.assertEqual((rows[0]['result'], rows[0]['reasons']), ('TIMEOUT', [KILLED]))

    def test_the_opened_design(self):
        self.importer('mkdir -p "$4"; echo \'%s\' > "$4/fusion.report.json"' % json.dumps(SOLIDS), 'echo "%s" >&2; exit 5' % KILLED)
        rows, md = self.run_check()
        self.assertEqual(rows[0]['result'], 'SOLIDS')
        self.assertEqual((rows[0]['opened']['result'], rows[0]['opened']['differences']), ('TIMEOUT', [KILLED]))
        self.assertIn('Fusion files opened as designs: 1 files: 1 TIMEOUT (1 of them a process ended by a signal, 0 out of time)', md)
        self.assertEqual(self.kept(), [])
        self.assertEqual(self.called(), ['--check', '-o'])
        rows, _ = self.run_check('--only-timeouts')
        self.assertEqual(self.called(), ['-o'])                                # the second stage asked again
        self.assertEqual((rows[0]['result'], rows[0]['opened']['result']), ('SOLIDS', 'TIMEOUT'))

    def test_the_plugins_import(self):
        checker = check_fusion.check_assembly.Checker(1, 60, os.path.join(self.cache, 'fusion-designs'))
        base = [check_fusion.autodesk2sc.CLI, '--plugins-dir', os.path.join(self.tmp.name, 'plugins')]
        p = check_fusion.plugin_design(1, self.design, os.path.join(self.tmp.name, 'out'), checker, base, '0' * 64, [], {})
        self.assertEqual((p['result'], p['differences']), ('TIMEOUT', [KILLED]))
        self.assertEqual(self.kept(), [])
        with open(os.path.join(self.bin, 'calls')) as f: self.assertIn('run', f.read())
        self.assertIn('1 TIMEOUT (1 of them a process ended by a signal, 0 out of time)', check_fusion.plugin_summary([{'opened': {'plugin': p}}]))
        # --only-timeouts --plugin takes the file again: a report whose plugin stage gave no result
        out = os.path.join(self.tmp.name, 'out'); os.makedirs(out, exist_ok=True)
        with open(os.path.join(out, 'check-fusion.json'), 'w') as f:
            json.dump({'files': 1, 'designs': [dict(row('big.f3d', 'SOLIDS'), opened={'result': 'DESIGN EXACT', 'plugin': p})]}, f)
        archive = os.path.join(self.tmp.name, 'plugin.zip'); open(archive, 'wb').close()
        self.importer('exit 1', 'exit 1')
        with unittest.mock.patch.object(check_fusion, 'install_plugin', return_value=base):
            rows, md = self.run_check('--only-timeouts', '--plugin', '--plugin-zip', archive)
        self.assertEqual(self.called(), ['-o'])                                # opened and imported again
        self.assertEqual((rows[0]['result'], rows[0]['opened']['plugin']['result'], rows[0]['opened']['plugin']['differences']), ('SOLIDS', 'TIMEOUT', [KILLED]))

    # One run, no timeout pass: a stage that has no result once is not started by the runs after.
    def record(self):
        with open(os.path.join(self.tmp.name, 'out', 'check-fusion.json')) as f: return json.load(f)

    def marks(self):
        return sorted(f for _d, _s, fs in os.walk(self.cache) for f in fs if f.endswith('.timeout'))

    def test_one_timeout_and_the_design_is_not_started_again(self):
        ca = check_fusion.check_assembly
        good = 'mkdir -p "$4"; echo \'%s\' > "$4/fusion.report.json"' % json.dumps(SOLIDS)
        self.importer(good, 'exit 1')
        rows, md = self.run_check('--no-design', '--no-cache')
        self.assertEqual((rows[0]['result'], self.called()), ('SOLIDS', ['--check']))
        self.assertIn('New timeouts: not known', md)
        self.importer('kill -9 $$', 'exit 1')
        rows, md = self.run_check('--no-design')             # it has no result, once
        self.assertEqual((rows[0]['result'], self.called(), len(self.marks())), ('TIMEOUT', ['--check'], 1))
        self.assertTrue(self.marks()[0].startswith('fusion-'))
        self.assertIn('New timeouts (designs and files of a stage that had a result in the run before and are TIMEOUT now): 1\n- `big.f3d` (solids): was SOLIDS', md)
        r = self.record()
        self.assertEqual((r['new_timeouts'], r['not_started'], r['marks']),
                         ([{'file': 'big.f3d', 'before': 'SOLIDS', 'route': 'solids'}], {'solids': 0, 'opened': 0, 'plugin': 0}, True))
        self.importer(good, 'exit 1')                         # it would be fast now: not started
        rows, md = self.run_check('--no-design')
        self.assertEqual((rows[0]['result'], rows[0]['reasons'], self.called()), ('TIMEOUT', [ca.ENDED_KEPT], []))
        self.assertIn('1 of them a process ended by a signal', md)
        self.assertIn('TIMEOUT now): none', md)
        r = self.record()
        self.assertEqual((r['new_timeouts'], r['not_started']['solids']), ([], 1))
        with open(os.path.join(self.tmp.name, 'out', 'check-fusion.log')) as f: log = f.read()
        self.assertIn('# designs: 1 (1 kept: timed out before, not started)\n', log)
        self.assertIn('not started (timed out before): solids 1\n', log)
        # by hand: the pass starts it, and what finishes there is started by the next run
        rows, _ = self.run_check('--no-design', '--only-timeouts')
        self.assertEqual((rows[0]['result'], self.called(), self.marks()), ('SOLIDS', ['--check'], []))
        rows, _ = self.run_check('--no-design')
        self.assertEqual(rows[0]['result'], 'SOLIDS')

    def test_a_timeout_of_a_report_before_this_rule_is_kept_without_another_attempt(self):
        self.importer('kill -9 $$', 'exit 1')
        self.run_check('--no-design', '--no-cache')           # a run that kept nothing
        self.assertEqual((self.called(), self.marks(), self.record()['marks']), (['--check'], [], False))
        rows, _ = self.run_check('--no-design')
        self.assertEqual((rows[0]['result'], self.called(), len(self.marks())), ('TIMEOUT', [], 1))
        self.assertTrue(check_fusion.check_assembly.is_kept(rows[0]['reasons'][0]))
        self.run_check('--no-design', '--only-timeouts')      # by hand: started
        self.assertEqual(self.called(), ['--check'])

    def test_the_opened_stage_is_kept_alone(self):
        self.importer('mkdir -p "$4"; echo \'%s\' > "$4/fusion.report.json"' % json.dumps(SOLIDS), 'echo "%s" >&2; exit 5' % KILLED)
        self.run_check()
        self.assertEqual((self.called(), len(self.marks())), (['--check', '-o'], 1))
        rows, _ = self.run_check()
        self.assertEqual((rows[0]['result'], rows[0]['opened']['result']), ('SOLIDS', 'TIMEOUT'))
        self.assertNotIn('-o', self.called())
        self.assertEqual(self.record()['not_started'], {'solids': 0, 'opened': 1, 'plugin': 0})
        with open(os.path.join(self.tmp.name, 'out', 'check-fusion.log')) as f: self.assertIn('# opened as designs: 1 files (1 kept: timed out before, not started)', f.read())

    def test_new_timeouts_by_stage(self):
        was = [dict(row('a.f3d', 'SOLIDS'), opened={'result': 'DESIGN EXACT', 'plugin': {'result': 'PLUGIN EXACT'}}), row('b.f3d', 'TIMEOUT')]
        now = [dict(row('a.f3d', 'SOLIDS'), opened={'result': 'TIMEOUT', 'plugin': {'result': 'TIMEOUT'}}), row('b.f3d', 'TIMEOUT'), row('c.f3d', 'TIMEOUT')]
        found = check_fusion.new_timeouts(now, was)
        self.assertEqual(found, [{'file': 'a.f3d', 'before': 'DESIGN EXACT', 'route': 'opened'}, {'file': 'a.f3d', 'before': 'PLUGIN EXACT', 'route': 'plugin'}])
        self.assertEqual(check_fusion.new_lines(found)[1:], ['- `a.f3d` (opened): was DESIGN EXACT', '- `a.f3d` (plugin): was PLUGIN EXACT'])
        self.assertTrue(check_fusion.new_lines([])[0].endswith(': none'))
        self.assertIsNone(check_fusion.new_timeouts(now, None))



if __name__ == '__main__':
    unittest.main()
