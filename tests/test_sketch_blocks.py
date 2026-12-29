"""Sketch blocks drawn as curves (docs/inventor/MAPPING.md "Sketch blocks"). Skipped without the
corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class SketchBlocks(unittest.TestCase):
    def losses(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        return json.loads(out)['loss']

    def check(self, name, blocks):
        losses = self.losses(name)
        named = [x for x in losses if x['code'] == 'sketch-block']
        self.assertEqual(len(named), blocks)
        self.assertEqual({x['severity'] for x in named}, {'degraded'})
        text = ' '.join(x['message'] for x in losses)
        for gone in ('4cf1124c', '18a9717e', 'f2568dcf', 'a curve of its profile was not found'):
            self.assertNotIn(gone, text)

    def test_a_mirrored_block_in_an_older_release(self):
        self.check('Window_Int_Frame_W_Left.ipt', 4)

    def test_a_block_of_blocks(self):
        self.check('FAB-P0010 - Lower Floating Plate V3.ipt', 2)

    def test_a_block_that_cannot_be_drawn_is_named(self):
        losses = self.losses('Upper Seat Cover.ipt')
        self.assertTrue(any('4cf1124c' in x['message'] and x['severity'] == 'dropped' for x in losses))


if __name__ == '__main__':
    unittest.main()
