"""A Delete Face that takes one of the two pieces of a body away, as the removal of that piece
(docs/inventor/MAPPING.md "Delete face", *A piece of a body*). Skipped without the corpus (never
committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class PieceTaken(unittest.TestCase):
    def read(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        removed = [c['params'] for c in result['commands'] if c['command'] == 'solid.remove']
        return result['loss'], [(r['name'], r['bodies']) for r in removed]

    def test_a_piece_opened_then_finished_goes_whole(self):
        loss, removed = self.read('elevator rib.ipt')
        self.assertEqual(removed, [('Delete Face3', ['Solid2'])])
        self.assertEqual([x for x in loss if x['code'] == 'feature-error'], [])
        said = [x['subject'] for x in loss if x['code'] == 'piece-taken-whole']
        self.assertEqual(said, ['Delete Face3', 'Delete Face4'])

    def test_a_named_face_stands_for_its_piece(self):
        loss, removed = self.read('Switch Mold_EP Group3_EP1.ipt')
        self.assertEqual(removed, [('Delete Face1', ['Solid1 (1)'])])
        self.assertEqual([x for x in loss if x['code'] in ('feature-error', 'piece-taken-whole')], [])

    def test_a_body_in_more_pieces_is_a_named_loss(self):
        loss, removed = self.read('474-3705-2.ipt')
        self.assertEqual(removed, [])
        self.assertIn('not in two pieces', ' '.join(x['message'] for x in loss if x['code'] == 'feature-error'))


if __name__ == '__main__':
    unittest.main()
