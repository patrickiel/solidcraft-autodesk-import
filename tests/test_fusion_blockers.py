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
                                                                     component('solids', 'feature-kind'), component('base', 'base-features-only')]}}},
                              {'opened': None}]}
        self.assertEqual(fusion_blockers.ended(report), "The last check's reading candidates: 2, of them 1 history kept, 1 history-differs")


if __name__ == '__main__':
    unittest.main()
