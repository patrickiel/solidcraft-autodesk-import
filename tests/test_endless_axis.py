"""A projected axis that bounds a profile has no ends in the file: it is drawn as far as the
profile uses it. Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


def part(name):
    """A bevel gear of Inventor's generator, wherever it lies in the corpus."""
    return next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)


def read(path):
    out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
    return json.loads(out)


def revolves(result):
    return {c['params']['name']: c['params'] for c in result['commands'] if c['command'] == 'solid.revolve'}


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class AnEndlessAxis(unittest.TestCase):
    def test_the_core_of_a_bevel_gear_joins_its_teeth(self):
        path = part('Engrenagem cônica22.ipt')
        if not path:
            self.skipTest('the part is not in the corpus')
        core = revolves(read(path)).get('Fixar corpo')
        self.assertIsNotNone(core)
        self.assertEqual(core['operation'], 'join')

    def test_the_join_after_the_pattern_takes_every_piece_of_the_only_body(self):
        path = part('22.10.2025-p3 -p3.ipt')
        if not path:
            self.skipTest('the part is not in the corpus')
        result = read(path)
        core = revolves(result).get('Ustal bryłę')
        self.assertIsNotNone(core)
        self.assertNotIn('targets', core)
        self.assertNotIn('feature-bodies', [x['code'] for x in result['loss'] if 'Ustal' in x['message']])


if __name__ == '__main__':
    unittest.main()
