"""The offset of an ellipse or a spline in a sketch is drawn and bounds a profile. Skipped
without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class AnOffsetCurve(unittest.TestCase):
    def check(self, name, feature):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        self.assertIn(feature, [c['params'].get('name') for c in result['commands']])
        notes = [x for x in result['loss'] if 'keeps the distance' in x['message']]
        self.assertTrue(notes)
        self.assertEqual({x['severity'] for x in notes}, {'degraded'})

    def test_beside_a_piece_of_an_ellipse(self):
        self.check('20_Cube_Insert_Kinematic_Mirrormount_Thorlabsadapter.ipt', 'Extrusion2')

    def test_past_the_ends_of_the_piece(self):
        self.check('1P.01.05.04-HB-PlatformFinala.ipt', 'Extrusion7')

    def test_beside_a_spline_and_trimmed(self):
        self.check('chimney.ipt', 'Revolution3')


if __name__ == '__main__':
    unittest.main()
