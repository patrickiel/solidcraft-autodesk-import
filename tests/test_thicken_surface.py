"""Thicken on a surface: the surface comes in as the file stores it now, is thickened and taken
away again (docs/inventor/MAPPING.md "Thicken"). Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class ThickenSurface(unittest.TestCase):
    def read(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        return json.loads(out)

    def thickened(self, name):
        result = self.read(name)
        # (the features that made the surface are losses; the Thicken is none)
        self.assertEqual([], [x for x in result['loss']
                              if x['severity'] == 'dropped' and x['subject'].startswith('Thicken')])
        self.assertIn('body-import', [x['code'] for x in result['loss']])
        commands = [c['command'] for c in result['commands']]
        i = commands.index('surface.thicken')
        self.assertIn('file.insert_step', commands[:i])
        self.assertEqual(commands[i + 1], 'solid.remove')
        return result['commands'][i]['params']

    def test_the_whole_surface(self):
        self.assertTrue(self.thickened('476-5580-1_VELCRO-LOOP.ipt')['thickness'].startswith('-('))

    def test_faces_of_a_surface(self):
        self.assertFalse(self.thickened('Drive Gear Offset Spacer A.ipt')['thickness'].startswith('-'))

    def test_the_surface_as_it_is_now(self):
        # a sheet turned all the way round and trimmed after: only what is left has the name
        self.thickened('A4.1.1.ipt')


if __name__ == '__main__':
    unittest.main()
