"""A sketch curve the file keeps as a spline near the true one, or as a piece of a closed spline,
is drawn and named. Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


def read(name):
    path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
    if not path:
        raise unittest.SkipTest('the part is not in the corpus')
    out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
    return json.loads(out)


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class ANearSpline(unittest.TestCase):
    def check(self, name, feature):
        result = read(name)
        self.assertIn(feature, [c['params'].get('name') for c in result['commands']])
        self.assertTrue([x for x in result['loss'] if 'near the true curve' in x['message'] and x['severity'] == 'degraded'])

    def test_a_spline_near_the_curve_bounds_a_profile_and_is_named(self):
        self.check('472-8511-A.ipt', 'Extrusion12')

    def test_a_piece_of_a_closed_spline_bounds_a_profile(self):
        self.check('9 inch Shaft.ipt', 'Extrusion1')


if __name__ == '__main__':
    unittest.main()
