"""Sculpt with an open surface that is no plane: the surface comes in as the file stores it and
divides the solid (docs/inventor/MAPPING.md "Sculpt"). Skipped without the corpus (never
committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class SculptOpen(unittest.TestCase):
    def test_the_surface_divides_the_solid(self):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', 'Layer1.ipt'), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        self.assertEqual([], [x for x in result['loss']
                              if x['severity'] == 'dropped' and x['subject'].startswith('Sculpt')])
        self.assertIn('body-import', [x['code'] for x in result['loss']])
        commands = result['commands']
        i = next(i for i, c in enumerate(commands) if c['command'] == 'solid.split_body')
        split, remove = commands[i]['params'], commands[i + 1]
        self.assertEqual(split['tool_sheet'], 'body')
        self.assertIn('file.insert_step', [c['command'] for c in commands[:i]])
        self.assertEqual(remove['command'], 'solid.remove')
        self.assertEqual(remove['params']['bodies'], [split['body_name'], *split['tool_body_features']])


if __name__ == '__main__':
    unittest.main()
