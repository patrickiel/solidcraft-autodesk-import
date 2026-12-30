"""Extrude to a face: walls that begin on a curved face too, and a cone taken past its rim
(docs/inventor/MAPPING.md "Where the walls end in the file"). Skipped without the corpus (never
committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class NearEnds(unittest.TestCase):
    def ends(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        dropped = [x['subject'] for x in result['loss'] if x['code'] == 'feature-error']
        return {c['params']['name']: c['params'].get('extend_to_face', False) for c in result['commands']
                if c['command'] == 'solid.extrude' and 'to' in c['params']}, dropped

    def test_walls_that_begin_on_a_curved_face(self):
        ends, dropped = self.ends('tige_ejection_douille.ipt')
        self.assertTrue(ends)
        self.assertEqual(dropped, [])

    def test_a_cone_past_its_rim(self):
        ends, _ = self.ends('JIS 1176 M12x40.ipt')
        self.assertEqual(ends, {'Extrusion1': True})

    def test_a_cone_that_covers_the_profile(self):
        ends, _ = self.ends('ISO 4762 - M5 x 16ISO.ipt')
        self.assertEqual(ends, {'Slot': False})


if __name__ == '__main__':
    unittest.main()
