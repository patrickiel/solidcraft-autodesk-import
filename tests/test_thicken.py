"""Thicken on faces of a solid: a layer in three steps, or the faces moved, as property 16 says
(docs/inventor/MAPPING.md "Thicken"). Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class Thicken(unittest.TestCase):
    def read(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        self.assertNotIn('feature-error', [x['code'] for x in result['loss']])
        return result

    def test_a_layer(self):
        result = self.read('Tread.ipt')
        commands = [c['command'] for c in result['commands']]
        i = commands.index('surface.thicken')
        self.assertEqual((commands[i - 1], commands[i + 1]), ('surface.offset', 'solid.remove'))
        self.assertIn('thicken-by-copy', [x['code'] for x in result['loss']])

    def test_faces_moved(self):
        result = self.read('polea sesion 2.ipt')
        commands = [c['command'] for c in result['commands']]
        self.assertEqual(commands.count('solid.offset_face'), 2)
        self.assertNotIn('surface.thicken', commands)

    def test_faces_moved_inward(self):
        result = self.read('FAB-P0050 - Wedge Only Mt Lower.ipt')
        moved = [c['params']['distance'] for c in result['commands']
                 if c['command'] == 'solid.offset_face' and c['params']['name'] == 'Thicken1']
        self.assertEqual(len(moved), 1)
        self.assertTrue(moved[0].startswith('-('))


if __name__ == '__main__':
    unittest.main()
