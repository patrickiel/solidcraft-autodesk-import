"""A cut across the bends of a sheet is made in the unfolded sheet, and so are the pattern and the
mirror that repeat it. Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class ACutAcrossTheBends(unittest.TestCase):
    def check(self, name, features):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        names = [c['params'].get('name') for c in result['commands']]
        for feature in features:
            around = [names.index(n) for n in (feature + '_unfold', feature, feature + '_refold')]
            self.assertEqual(around, sorted(around))
        notes = [(x['subject'], x['severity']) for x in result['loss'] if x['code'] == 'cut-across-bends']
        self.assertEqual(notes, [(f, 'degraded') for f in features])

    def test_a_cut(self):
        self.check('Alu C Half Thick 1x3x1x8.ipt', ['Notch'])

    def test_its_pattern_and_mirror(self):
        self.check('Alu Angle 1x1x11.ipt', ['Notch', 'Notch Pattern', 'Everything Mirrored'])


if __name__ == '__main__':
    unittest.main()
