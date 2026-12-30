"""An extrude or a revolve whose profile is open in its sketch is made from the closed outline
the file stores. Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class AnOpenProfile(unittest.TestCase):
    def check(self, name, feature):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        names = [c['params'].get('name') for c in result['commands']]
        self.assertIn(feature, names)
        self.assertIn(feature + '_profile', names)
        notes = [x for x in result['loss'] if x['code'] == 'open-profile']
        self.assertEqual([(x['subject'], x['severity']) for x in notes], [(feature, 'degraded')])

    def test_an_extrude(self):
        self.check('Spring Hinge Nylon Bushing.ipt', 'Extrusion6')

    def test_an_arc_in_it(self):
        self.check('STAWPER 4.0.ipt', 'Extrusion2')

    def test_a_revolve(self):
        self.check('FLC-LCD-1600x1200-17.ipt', 'Revolution1')


if __name__ == '__main__':
    unittest.main()
