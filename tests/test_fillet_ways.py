"""A fillet of several edges that SolidCraft builds, but not as the file has it, asked as one
fillet for each edge (docs/inventor/MAPPING.md "A fillet that builds another body"), in the command
script: `seitenteil.ipt` (two such fillets, of 4 and 3 edges) through tests/standin_fillets.py,
which spoils a fillet of several edges and gives everything else to the real solidcraft-cli. The
plugin's side has its tests in `inventor_core::selfcheck`.
Needs the built `autodesk2sc` and solidcraft-cli."""
import json, os, shutil, subprocess, sys, tempfile, unittest
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(HERE)
sys.path.insert(0, ROOT)
import autodesk2sc

AS_ONE = ['Rundung2', 'Rundung3', 'Rundung4']


@unittest.skipUnless(shutil.which(autodesk2sc.CLI) and os.path.isfile(os.path.join(ROOT, 'target', 'release', 'autodesk2sc')), 'needs solidcraft-cli and the built autodesk2sc')
@unittest.skipIf(os.name == 'nt', 'the stand-in is started by its first line')
class EdgeByEdge(unittest.TestCase):
    def run_part(self, alone):
        """The report, the names of the written script's fillets, and those of each run."""
        with tempfile.TemporaryDirectory() as tmp:
            bin_dir, out, log = (os.path.join(tmp, n) for n in ('bin', 'out', 'runs.log'))
            os.makedirs(bin_dir)
            shutil.copy(os.path.join(HERE, 'standin_fillets.py'), os.path.join(bin_dir, 'solidcraft-cli'))
            os.chmod(os.path.join(bin_dir, 'solidcraft-cli'), 0o755)
            env = dict(os.environ, PATH=bin_dir + os.pathsep + os.environ['PATH'], STANDIN_CLI=shutil.which(autodesk2sc.CLI), STANDIN_LOG=log, STANDIN_ALONE=alone)
            ran = subprocess.run([autodesk2sc.tool(), os.path.join(ROOT, 'tests', 'fixtures', 'seitenteil.ipt'), '-o', out], capture_output=True, text=True, env=env)
            self.assertTrue(os.path.exists(os.path.join(out, 'seitenteil.report.json')), ran.stdout + ran.stderr)
            self.assertFalse([n for n in os.listdir(out) if 'probe' in n])
            report = json.load(open(os.path.join(out, 'seitenteil.report.json'), encoding='utf-8'))
            script = json.load(open(os.path.join(out, 'seitenteil.json'), encoding='utf-8'))
            return report, [c['params']['name'] for c in script if c['command'] == 'solid.fillet'], [json.loads(l) for l in open(log)]

    def test_both_fillets_are_split_and_the_part_is_exact(self):
        report, fillets, runs = self.run_part('right')
        self.assertEqual(runs[0], AS_ONE)
        self.assertEqual(report['reference']['verdict'], 'exact')
        self.assertEqual(fillets, ['Rundung2', 'Rundung3', 'Rundung3 edge 2', 'Rundung3 edge 3', 'Rundung3 edge 4', 'Rundung4', 'Rundung4 edge 2', 'Rundung4 edge 3'])
        self.assertEqual([(l['code'], l['subject']) for l in report['loss']], [('fillet-way', 'Rundung3'), ('fillet-way', 'Rundung4')])

    def test_what_does_not_give_the_stored_solid_is_not_kept(self):
        report, fillets, runs = self.run_part('wrong')
        self.assertIn('Rundung3 edge 2', runs[-1])
        self.assertEqual(report['reference']['verdict'], 'differs')
        self.assertEqual(fillets, AS_ONE)
        self.assertEqual(report['reference']['departs']['at'], 'Rundung3')
        self.assertEqual([l['code'] for l in report['loss']], ['feature-departs'])


if __name__ == '__main__':
    unittest.main()
