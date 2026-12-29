"""Rib: a wall from open curves of a sketch (docs/inventor/MAPPING.md "Rib"). Skipped without the
corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class Rib(unittest.TestCase):
    def read(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        ribs = {c['params']['name']: c['params'] for c in result['commands'] if c['command'] == 'solid.rib'}
        return ribs, result['loss']

    def test_along_the_normal(self):
        ribs, loss = self.read('M178-3502.ipt')
        self.assertEqual(ribs['Rib1']['direction'], 'normal')
        self.assertEqual(loss_of(loss, 'Rib1'), [])

    def test_in_the_plane(self):
        ribs, loss = self.read('IsometricFive.ipt')
        self.assertNotIn('direction', ribs['Rib1'])
        self.assertTrue(ribs['Rib1']['extend'])
        self.assertEqual(loss_of(loss, 'Rib1'), [])

    def test_on_one_side(self):
        ribs, loss = self.read('Paper Holder.ipt')
        self.assertEqual(ribs['Rib2']['sketch'], 'Rib2_middle')
        self.assertEqual(loss_of(loss, 'Rib2'), ['rib-one-side'])

    def test_several_lines_of_curves(self):
        ribs, loss = self.read('Power Switch Tab.ipt')
        self.assertEqual(ribs, {})
        self.assertIn('separate lines of curves', ' '.join(x['message'] for x in loss))


def loss_of(loss, name):
    return [x['code'] for x in loss if x['subject'] == name]


if __name__ == '__main__':
    unittest.main()
