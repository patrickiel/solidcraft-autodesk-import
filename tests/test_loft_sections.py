"""Loft: a section taken from the model (docs/inventor/MAPPING.md "Loft"). Skipped without the
corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class LoftSections(unittest.TestCase):
    def read(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        lofts = {c['params']['name']: [s['sketch'] for s in c['params']['sections']]
                 for c in result['commands'] if c['command'] == 'solid.loft'}
        return lofts, result['loss']

    def test_one_section_from_the_model(self):
        lofts, loss = self.read('mk1.ipt')
        self.assertEqual(len(lofts['Loft2']), 2)
        self.assertEqual(lofts['Loft2'][1], 'Loft2_section2')
        self.assertEqual(codes(loss, 'Loft2'), ['loft-section'])

    def test_both_sections_from_the_model(self):
        lofts, loss = self.read('Lenkteil_zum_Rad.ipt')
        self.assertEqual(lofts['Erhebung1'], ['Erhebung1_section1', 'Erhebung1_section2'])
        self.assertEqual(codes(loss, 'Erhebung1'), ['loft-section'] * 2)

    def test_a_line_that_faces_an_arc(self):
        lofts, loss = self.read('PROBLEMA1.ipt')
        self.assertNotIn('Solevación2', lofts)
        self.assertEqual(codes(loss, 'Solevación2'), ['feature-error'])


def codes(loss, name):
    return [x['code'] for x in loss if x['subject'] == name]


if __name__ == '__main__':
    unittest.main()
