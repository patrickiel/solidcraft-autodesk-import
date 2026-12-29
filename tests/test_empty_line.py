"""A line of length zero in the way round a profile is passed over: the profile is the one of the
other curves. Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class EmptyLine(unittest.TestCase):
    def check(self, name, feature, command):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        self.assertIn((command, feature), [(c['command'], c['params'].get('name')) for c in result['commands']])
        self.assertNotIn('feature-error', [x['code'] for x in result['loss']])
        # the line itself is still named
        self.assertTrue(any(x['code'] == 'sketch-entity' and 'length zero' in x['message'] for x in result['loss']))

    def test_in_an_extrude(self):
        self.check('Cartridge Stop.ipt', 'Extrusion5', 'solid.extrude')

    def test_in_a_revolve(self):
        self.check('Rivet GB_T 1014-1986-2 X 4.ipt', 'Revolution 1', 'solid.revolve')


if __name__ == '__main__':
    unittest.main()
