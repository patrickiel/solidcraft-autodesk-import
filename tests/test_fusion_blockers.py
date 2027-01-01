"""tools/fusion_blockers.py: what it counts from the components `autodesk2sc --history-blockers`
gives (no SolidCraft, no Fusion file needed)."""
import os, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import fusion_blockers


def part(name, history='refused', reasons=(), bodies=1, follows=()):
    given = [{'reason': r, 'features': 1, 'follows': r in follows} for r in reasons]
    return {'name': name, 'bodies': bodies, 'left_out': 0, 'history': history, 'reasons': given}


SPLIT, SHELL, LOFT, TWO = 'feature-kind: Split', 'feature-kind: Shell', 'feature-kind: Loft', 'extrude-sides: two sides'
ANSWERS = {
    'big.f3d': (9000, [part('a', reasons=[SPLIT]), part('b', reasons=[SPLIT, SHELL]), part('c', reasons=[SHELL, SPLIT]),
                       part('d', 'read'), part('e', 'base'), part('no bodies', reasons=[LOFT], bodies=0)]),
    'small.f3d': (100, [part('f', reasons=[SPLIT]), part('g', reasons=[SHELL, LOFT, TWO]),
                        part('h', reasons=[TWO, 'combine-body: body made by Split', SPLIT], follows=['combine-body: body made by Split'])]),
}


class Counts(unittest.TestCase):
    parts = fusion_blockers.components(ANSWERS)

    def test_only_components_with_solid_bodies_count_and_what_follows_is_no_reason(self):
        self.assertEqual(len(self.parts), 8)
        self.assertEqual([p[4] for p in self.parts if p[2] == 'h'], [frozenset([TWO, SPLIT])])

    def test_a_reason_is_counted_alone_and_among_others(self):
        rows = {r[0]: r[1:] for r in fusion_blockers.singles(self.parts)}
        self.assertEqual(rows[SPLIT], (2, 2, 3, 'small.f3d'))
        self.assertEqual(rows[SHELL], (0, 0, 3, ''))
        self.assertEqual(fusion_blockers.singles(self.parts)[0][0], SPLIT)

    def test_a_pair_frees_what_each_of_it_frees_too(self):
        self.assertEqual(fusion_blockers.groups(self.parts, 2), [((SHELL, SPLIT), 2, 4), ((TWO, SPLIT), 1, 3)])
        self.assertEqual(fusion_blockers.groups(self.parts, 3), [((TWO, LOFT, SHELL), 1, 1)])

    def test_the_greedy_order_counts_what_a_step_frees_after_those_before(self):
        self.assertEqual(fusion_blockers.greedy(self.parts, 3), [(SPLIT, 2, 2), (SHELL, 2, 4), (TWO, 1, 5)])
        self.assertEqual(len(fusion_blockers.greedy(self.parts, 15)), 4)

    def test_the_first_line_says_it_is_an_upper_bound(self):
        text = fusion_blockers.text(self.parts, [('x.f3z', 'no ZIP archive')], 3)
        self.assertEqual(text.splitlines()[0], fusion_blockers.FIRST)
        self.assertIn('upper bound', fusion_blockers.FIRST)
        self.assertIn('Components with solid bodies: 8 in 3 files: 1 candidates, 1 base features only, 0 in designs that store no history, 6 refused', text)
        more = self.parts + [('none.f3d', 5, 'n', 'no-history', frozenset())] * 2
        self.assertIn('10 in 3 files: 1 candidates, 1 base features only, 2 in designs that store no history, 6 refused', fusion_blockers.text(more, [], 3))
        self.assertEqual(fusion_blockers.singles(more), fusion_blockers.singles(self.parts))
        self.assertIn('Files not read: 1 (x.f3z: no ZIP archive)', text)
        self.assertIn('    2 (  2) /     3  ' + SPLIT, text)
        self.assertIn('   1.     2 /     2  %s  [small.f3d]' % SPLIT, text)

    def test_the_last_check_says_how_its_candidates_ended(self):
        component = lambda outcome, reason=None: {'outcome': outcome, 'reason': reason}
        report = {'designs': [{'opened': {'history': {'components': [component('history'), component('solids', 'history-differs'),
                                                                     component('solids', 'feature-kind'), component('base', 'base-features-only'),
                                                                     component('base', 'forms-only')]}}},
                              {'opened': None}]}
        self.assertEqual(fusion_blockers.ended(report), "The last check's reading candidates: 2, of them 1 history kept, 1 history-differs")


def said_of(outcome, reason=None, what=None, message=None, name='x'):
    return {'name': name, 'outcome': outcome, 'checked': outcome == 'history' or reason in ('history-differs', 'history-rebuild'), 'reason': reason, 'what': what, 'message': message}


LARGER = 'SolidCraft did not open the history (Fillet12: not supported yet: the fillet is larger than the faces beside its edges allow, at the edge at (-6.000, 0.000, 8.000): the rolling ball does not fit a face it rolls on; it builds at a radius of 5.999999 mm; My Chamfer3 (2): the chamfer is larger, limited by the face containing (1.0, 2.0, 3.0) (tangent propagation; with it off, tangent_chain: false, (nested) only); the largest distance that fits is 1.5 mm)'
MOVED = 'move-body: one of an extrude\'s several bodies'
WHOLE = {
    'whole.f3d': (1, [part('a', 'read'), part('base', 'base')]),
    'base.f3d': (1, [part('a', 'base'), part('b', 'no-history')]),
    'split.f3d': (1, [part('a', reasons=[SPLIT]), part('b', 'read')]),
    'split2.f3d': (1, [part('a', reasons=[SPLIT])]),
    'both.f3d': (1, [part('a', reasons=[SPLIT, SHELL]), part('a', reasons=[SHELL, 'combine-body: body made by Split'], follows=['combine-body: body made by Split'])]),
    'three.f3d': (1, [part('a', reasons=[SPLIT, SHELL, 'feature-kind: 0BADF00D'])]),
    'refused.f3d': (1, [part('a', 'read'), part('a', 'read'), part('c', 'read')]),
    'mixed.f3d': (1, [part('a', 'read'), part('b', reasons=[SHELL])]),
    'moved.f3d': (1, [part('a', reasons=[MOVED, SPLIT])]),
    'new.f3d': (1, [part('a', 'read')]),
    'slow.f3d': (1, [part('a', 'read'), part('b', 'read')]),
}
REPORT = {'designs': [
    {'file': 'whole.f3d', 'opened': {'result': 'DESIGN EXACT', 'history': {'components': [said_of('history', name='a'), said_of('base', 'base-features-only', name='base')]}}},
    {'file': 'split.f3d', 'opened': {'history': {'components': [said_of('solids', 'feature-kind', name='a'), said_of('history', name='b')]}}},
    {'file': 'refused.f3d', 'opened': {'history': {'components': [said_of('history', name='a'), said_of('solids', 'history-rebuild', name='a'),
                                                                 said_of('solids', 'history-differs', 'volume, area', name='c')]}}},
    {'file': 'mixed.f3d', 'opened': {'history': {'components': [said_of('solids', 'history-not-checked', name='a')]}}},
    {'file': 'new.f3d', 'opened': {'history': {'components': [said_of('solids', 'fillet-edge', name='a')]}}},
    {'file': 'slow.f3d', 'opened': {'result': 'TIMEOUT'}},
    {'file': 'whole.f3d', 'design': 'member', 'opened': None},
]}


class Whole(unittest.TestCase):
    files, sizes = fusion_blockers.by_file(WHOLE, fusion_blockers.checks(REPORT))
    counts = fusion_blockers.whole(files, sizes)

    def test_a_reason_is_a_step_of_the_plan_a_step_of_its_own_or_a_body_with_no_chain(self):
        self.assertEqual(fusion_blockers.step(SPLIT), ('reading', 'Split', 'medium', True))
        self.assertEqual(fusion_blockers.step('pattern-kind: of features')[1], 'Patterns of features')
        self.assertEqual(fusion_blockers.step('pattern-kind: of faces')[1], 'Other pattern forms')
        self.assertEqual(fusion_blockers.step('feature-kind: 0BADF00D'), ('reading', 'feature-kind: 0BADF00D', 'medium', False))
        self.assertEqual(fusion_blockers.step(MOVED), ('no chain', MOVED, None, False))
        self.assertEqual(fusion_blockers.step('move-body: bodies of another component')[0], 'reading')
        # a PCBExtrude holds no profile: no step reads it, a PCBHole is a step
        self.assertEqual(fusion_blockers.step('feature-kind: PCBExtrude')[0], 'no chain')
        self.assertEqual(fusion_blockers.step('fillet-kind: tangency weight')[0], 'no chain')
        self.assertEqual(fusion_blockers.step('fillet-kind: variable radius')[0], 'reading')
        self.assertEqual(fusion_blockers.step('feature-kind: PCBHole'), ('reading', 'PCBHole', 'small', True))
        for name, size, starts in fusion_blockers.STEPS:
            self.assertIn(size, fusion_blockers.SIZES)
            self.assertEqual(fusion_blockers.step(starts[0])[1], name)

    def test_what_solidcraft_says_is_kept_without_names_places_and_numbers(self):
        self.assertEqual(fusion_blockers.said(LARGER), ['the fillet is larger than the faces beside its edges allow: the rolling ball does not fit a face it rolls on', 'the chamfer is larger'])
        one = "SolidCraft does not build the feature Base Feature1 (4) of the history (solid 'third party' has 36 edges off by 1.3e-3 mm; solid #5: `Body1` Is healed)"
        self.assertEqual(fusion_blockers.said(one), ['NAME has N edges off by N mm'])
        self.assertEqual(fusion_blockers.said('SolidCraft could not be asked whether the history gives the stored solids'), [])

    def test_a_file_holds_a_history_when_a_component_can_have_one(self):
        self.assertNotIn('base.f3d', self.files)
        self.assertEqual((self.files['whole.f3d']['components'], self.files['whole.f3d']['apart'], self.files['whole.f3d']['whole']), (1, 1, 1))
        self.assertEqual(self.counts['files'], 10)
        self.assertEqual((self.counts['now'], self.counts['unchecked']), (1, 1))

    def test_every_thing_that_holds_a_file_back_is_named_by_its_class(self):
        holds = lambda f: dict(self.files[f]['holds'])
        self.assertEqual(holds('both.f3d'), {('reading', 'Split'): 1, ('reading', 'Shell'): 2})
        self.assertEqual(holds('refused.f3d'), {('check', 'SolidCraft: not kept by the check'): 1, ('check', 'differs: volume, area'): 1})
        self.assertEqual(holds('mixed.f3d'), {('check', 'not checked'): 1, ('reading', 'Shell'): 1})
        self.assertEqual(holds('moved.f3d'), {('no chain', MOVED): 1, ('reading', 'Split'): 1})
        self.assertEqual(holds('slow.f3d'), {('check', 'the design was not opened in time'): 2})
        self.assertEqual((holds('new.f3d'), self.files['new.f3d']['unchecked']), ({}, 1))
        told = fusion_blockers.by_file(WHOLE, fusion_blockers.checks(REPORT, {'new.f3d': {'history': {'components': [said_of('solids', 'history-not-checked', message=LARGER, name='a')]}}}))[0]
        self.assertEqual(sorted(b for _, b in told['new.f3d']['holds']), ['SolidCraft: the chamfer is larger', 'SolidCraft: the fillet is larger than the faces beside its edges allow: the rolling ball does not fit a face it rolls on'])

    def test_the_files_are_counted_by_what_holds_them(self):
        c = self.counts
        self.assertEqual(c['classes'], {'reading': 4, 'check': 2, 'check + reading': 1, 'no chain + reading': 1})
        self.assertEqual((c['at_most'], c['listed'], c['at_most_lifted'], c['never'], c['only_check'], c['only_solidcraft']), (6, 5, 9, 1, 2, 0))
        only = fusion_blockers.whole(*fusion_blockers.by_file({'new.f3d': WHOLE['new.f3d']}, fusion_blockers.checks(REPORT, {'new.f3d': {'history': {'components': [said_of('solids', 'history-not-checked', message=LARGER.split('; My Chamfer')[0] + ')', name='a')]}}})))
        self.assertEqual((only['only_check'], only['only_solidcraft']), (1, 1))
        rows = {r[1]: r[2:5] for r in c['rows']}
        self.assertEqual(rows['Split'], (5, 5, 2))
        self.assertEqual(rows['Shell'], (4, 3, 0))

    def test_the_order_takes_the_most_whole_files_for_the_size_looking_ahead(self):
        self.assertEqual([(r[0], r[3], r[4], r[5]) for r in self.counts['order']],
                         [('Split', 2, 4, 6), ('Shell', 1, 5, 8), ('feature-kind: 0BADF00D', 1, 6, 9)])
        sets = {frozenset(['a', 'b']): 5, frozenset(['c']): 1, frozenset(['a', 'b', 'c', 'd']): 9}
        sizes = {'a': 'small', 'b': 'small', 'c': 'small', 'd': 'large'}
        self.assertEqual(fusion_blockers.order(sets, sizes), [('a', 0, 0), ('b', 5, 5), ('c', 1, 6), ('d', 9, 15)])
        self.assertEqual(fusion_blockers.order({frozenset('abcd'): 2}, dict(sizes, d='small'), ahead=3)[-1], ('d', 2, 2))

    def test_the_text_says_first_that_these_are_upper_bounds(self):
        text = fusion_blockers.whole_text(self.counts, [('x.f3z', 'timeout')])
        self.assertEqual(text.splitlines()[0], fusion_blockers.WHOLE_FIRST)
        self.assertIn('Upper bounds', fusion_blockers.WHOLE_FIRST)
        self.assertIn('Files that hold a history: 10, with 16 components that can have one; 3 components hold theirs, 1 are read and not checked since', text)
        self.assertIn('Whole today: 1 (and 1 more', text)
        self.assertIn('Whole at most once the reading is complete: 6; with the check\'s refusals lifted too: 9; never, as bodies with no chain stand: 1', text)
        self.assertIn('      5 /    5 /    2  Split  [split2.f3d]', text)
        self.assertIn('   3.    1 /    6 /    9  medium ~ feature-kind: 0BADF00D', text)
        self.assertIn('Files not read: 1 (x.f3z: timeout)', text)


if __name__ == '__main__':
    unittest.main()
