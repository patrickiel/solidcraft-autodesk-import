"""Face fillets as fillets of the edges their two sides share (docs/inventor/MAPPING.md
"Face fillet"). Skipped without the corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class FaceFillet(unittest.TestCase):
    def fillets(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        result = json.loads(out)
        self.assertEqual([x for x in result['loss'] if x['code'] == 'feature-error'], [])
        return {c['params']['name']: c['params'] for c in result['commands'] if c['command'] == 'solid.fillet'}

    def test_the_edge_two_faces_share_is_rounded(self):
        fillets = self.fillets('Mini Lights Yellow.ipt')
        self.assertEqual(len(fillets['Face Fillet1']['edges']), 1)
        self.assertIs(fillets['Face Fillet1']['tangent_chain'], False)

    def test_every_edge_the_round_runs_on_along_is_named(self):
        fillets = self.fillets('obudowa_wirnika-silnik.ipt')
        edges = [len(fillets[f'Zaokrąglenie powierzchni{i}']['edges']) for i in (1, 2, 3, 4)]
        self.assertEqual(edges, [1, 5, 1, 1])


if __name__ == '__main__':
    unittest.main()
