"""A lost feature that made a body which a later one joined into the solid counts as a change of
the solid. Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

# two sheet metal plates, each a body of its own until `Bend1` makes one solid of them
PART = os.path.join(ROOT, 'corpus', 'inventor', 'files', 'autodesk-fishing-rod', 'Fishing Rod', 'Workspaces',
                    'Swing Arm - Left.ipt')


@unittest.skipUnless(os.path.exists(PART), 'needs corpus/inventor/files')
class ABodyJoinedLater(unittest.TestCase):
    def test_the_features_that_made_it_changed_the_solid(self):
        out = subprocess.run([autodesk2sc.tool(), PART, '--json', '--no-run'], capture_output=True, check=True).stdout
        lost = {x['name']: x['solid'] for x in json.loads(out)['not_carried_over']}
        self.assertEqual([lost.get(n) for n in ('Plate1', 'Plate2', 'Bend1')], ['changed'] * 3, lost)


if __name__ == '__main__':
    unittest.main()
