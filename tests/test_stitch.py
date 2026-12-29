"""A Stitch Surface that makes a solid, as an import of that solid (docs/inventor/MAPPING.md
"Imported and derived bodies"). Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class Stitch(unittest.TestCase):
    def read(self, name, folder='**'):
        found = sorted(glob.glob(os.path.join(FILES, folder, glob.escape(name)), recursive=True))
        if not found:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), found[0], '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        steps = [c['params']['name'] for c in result['commands'] if c['command'] in ('file.insert_step', 'solid.extrude')]
        return steps, {x['subject']: x for x in result['loss'] if x['code'] in ('body-import', 'feature-error', 'feature-kind')}

    def test_the_solid_comes_in_and_the_cut_after_it_stays(self):
        steps, loss = self.read('474-4545-1 RAW ISCHIUM.ipt')
        self.assertEqual(steps, ['Stitch Surface1', 'FINISH CUT'])
        self.assertEqual(loss['Stitch Surface1']['code'], 'body-import')
        self.assertIn('stitches surfaces', loss['Stitch Surface1']['message'])

    def test_a_stitch_that_closes_a_body_there_already_is_lost(self):
        steps, loss = self.read('472-5321.ipt')
        self.assertFalse([s for s in steps if s.startswith('Stitch')])
        said = [x['message'] for s, x in loss.items() if s.startswith('Stitch')]
        self.assertTrue(said and all('closes a body that is in the part already' in m for m in said), said)

    def test_a_stitch_that_made_only_a_surface_is_named(self):
        steps, loss = self.read('MB1-194-3E1002C__REAR-PANEL_105.ipt')
        self.assertEqual(loss['Stitch Surface1']['code'], 'feature-kind')
        self.assertIn('Stitch Surface2', steps)


if __name__ == '__main__':
    unittest.main()
