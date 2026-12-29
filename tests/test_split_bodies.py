"""A split divides a solid into two bodies, at a plane or along the curves of a sketch; a trim along
curves keeps one of them. Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class ASplit(unittest.TestCase):
    def split(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        commands = json.loads(out)['commands']
        at = next(i for i, c in enumerate(commands) if c['command'] == 'solid.split_body')
        after = commands[at + 1]['command'] if at + 1 < len(commands) else None
        return commands[at]['params'], after

    def test_two_bodies_at_a_plane(self):
        params, after = self.split('04-RaspberryPiZeroW.ipt')
        self.assertEqual((params['body'], params['body_name']), ('Body2', 'Solid4'))
        self.assertEqual(params['plane']['normal'], [0.0, 1.0, 0.0])
        self.assertNotEqual(after, 'solid.remove')

    def test_two_bodies_along_curves(self):
        params, after = self.split('FAB-OX0018-Base.ipt')
        self.assertEqual(params['curves'], ['l9', 'l10', 'l11'])
        self.assertNotIn('plane', params)
        self.assertNotEqual(after, 'solid.remove')

    def test_a_trim_along_curves(self):
        params, after = self.split('Servo mount top v2.ipt')
        self.assertIn('keep_name_at', params)
        self.assertEqual(after, 'solid.remove')


if __name__ == '__main__':
    unittest.main()
