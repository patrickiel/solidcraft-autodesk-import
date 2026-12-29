"""Extrudes that end or start at a plane at a slant to their sketch (docs/inventor/MAPPING.md
"Extrude"). Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class TiltedEnds(unittest.TestCase):
    def read(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        dropped = [x['subject'] for x in result['loss'] if x['code'] == 'feature-error']
        extrudes = {c['params']['name']: c['params'] for c in result['commands'] if c['command'] == 'solid.extrude'}
        return extrudes, dropped, result['loss']

    def test_a_slanted_plane_is_given_as_a_plane_and_named(self):
        for name in ('StairColumn.ipt', '20_Cube_Insert_Mirror_Stairs_v3.ipt'):
            extrudes, dropped, loss = self.read(name)
            self.assertEqual(dropped, [], name)
            planes = [p[k]['plane'] for p in extrudes.values() for k in ('to', 'from')
                      if isinstance(p.get(k), dict)]
            self.assertTrue(planes, name)
            for plane in planes:
                self.assertAlmostEqual(sum(v * v for v in plane['normal']), 1, 6)
            self.assertTrue(any(x['code'] == 'extrude-extent' and 'at a slant' in x['message'] for x in loss), name)

    def test_a_flat_face_is_taken_past_its_edges(self):
        extrudes, _, _ = self.read('00_lightsheetchip.ipt')
        self.assertIs(extrudes['Extrusion3'].get('extend_to_face'), True)

    def test_a_taper_to_a_slanted_plane_is_a_named_loss(self):
        extrudes, dropped, _ = self.read('00_beam.ipt')
        self.assertTrue(dropped)
        for p in extrudes.values():
            self.assertFalse('taper' in p and isinstance(p.get('to'), dict))


if __name__ == '__main__':
    unittest.main()
