"""Rectangular patterns with a direction that copies nothing or a negative spacing
(docs/inventor/MAPPING.md "Patterns"). Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class PatternRows(unittest.TestCase):
    def patterns(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        self.assertEqual([x for x in result['loss'] if x['code'] == 'feature-error'], [])
        return ([c['params'] for c in result['commands'] if c['command'] == 'solid.pattern.rectangular'],
                [x for x in result['loss'] if x['code'] == 'pattern-count'])

    def test_a_direction_that_copies_nothing_is_left_out_and_named(self):
        patterns, losses = self.patterns('TSM-120-01-T-DV-P_body.ipt')
        self.assertEqual(len(patterns), 1)
        self.assertEqual((patterns[0]['count1'], patterns[0]['spacing1']), ('d4', 'd6'))
        self.assertNotIn('count2', patterns[0])
        self.assertTrue(any('direction 2' in x['message'] for x in losses))

    def test_a_negative_spacing_runs_the_other_way(self):
        patterns, _ = self.patterns('474-3204.ipt')
        self.assertEqual((patterns[0]['count1'], patterns[0]['spacing1']), ('d13', '-d15'))


if __name__ == '__main__':
    unittest.main()
