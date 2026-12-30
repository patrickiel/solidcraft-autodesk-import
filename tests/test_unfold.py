"""A sheet is unfolded and folded back as the file does it, its flanges have the width of
their own stretch, and of a parameter held twice the value in use counts. Skipped without the
corpus (never committed)."""
import glob, json, os, subprocess, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc

FILES = os.path.join(ROOT, 'corpus', 'inventor', 'files')


@unittest.skipUnless(os.path.isdir(FILES), 'needs corpus/inventor/files')
class Unfold(unittest.TestCase):
    def commands(self, name):
        path = next(iter(sorted(glob.glob(os.path.join(FILES, '**', glob.escape(name)), recursive=True))), None)
        if not path:
            self.skipTest('the part is not in the corpus')
        out = subprocess.run([autodesk2sc.tool(), path, '--json', '--no-run'], capture_output=True, check=True).stdout
        return json.loads(out)['commands']

    def kinds(self, commands, *names):
        """The commands of the named features, which have to come in this order."""
        order = [c['params'].get('name') for c in commands]
        places = [order.index(n) for n in names]
        self.assertEqual(places, sorted(places))
        return [commands[i]['command'] for i in places]

    def test_a_part_that_ends_unfolded(self):
        commands = self.commands('De  truc Y dan trai.ipt')
        self.assertEqual(self.kinds(commands, 'Unfold1'), ['sheet.unfold'])
        self.assertNotIn('sheet.refold', [c['command'] for c in commands])

    def test_flanges_with_a_width_of_their_own(self):
        commands = self.commands('CE-3.1.2.ipt')
        self.assertEqual(self.kinds(commands, 'Unfold1', 'Cut1', 'Refold1'),
                         ['sheet.unfold', 'solid.extrude', 'sheet.refold'])
        plate = next(c['params'] for c in commands if c['params'].get('name') == 'Plate4')
        # 30 mm free at both ends, and the bite of a bend at one of them (with these and the face
        # below SolidCraft builds exactly the stored solid)
        self.assertEqual((plate['start_setback'], plate['end_setback']), ('30 mm', '31 mm'))
        # the sheet is told by a face, so that its front is known
        self.assertTrue(any(c['command'] == 'sheet.recognize' and 'face' in c['params'] for c in commands))

    def test_a_parameter_held_twice(self):
        for name in ('CE-3.1.2.ipt', 'CE-4.1.3b.ipt'):
            values = {c['params']['name']: c['params']['expression'] for c in self.commands(name)
                      if c['command'] == 'parameters.add'}
            self.assertEqual(values['Thickness'], '0.5 mm', name)


if __name__ == '__main__':
    unittest.main()
