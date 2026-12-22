"""tools/how_it_works.py: every sentence of the page still has its source, and a source that is gone shows."""
import contextlib, datetime, io, os, sys, tempfile, unittest
from unittest import mock
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'tools'))
import how_it_works as how

NOW = datetime.datetime(2026, 12, 22, 10, 0)
STATUS = """# Status
**Known wrong**: 3 solids come in
twice (`docs/x.md` "Y"); the report names them.

## Where it stands
Of 20 files 15 hold a history. **4 files are whole
today**, more later.
**At most 9 files are whole once the reading is complete**, 12 were SolidCraft to keep every history read.

| Step | Size | Whole files gained | Whole so far | Holds |
|---|---|---|---|---|
| 1. Read since run 2: mirrors | large | 2 | 6 | 1 |
| 2. Split of `X` ~ | small | 1 | 7 | 1 |

- **Parts that are not exact** (by parts): `sketch-face` 30,
  `new-code` 20.
- **No reference**: `other` 5
"""


class HowItWorks(unittest.TestCase):
    def data(self):
        with mock.patch.object(how, 'due', return_value=''), mock.patch.object(how.release, 'busy', return_value=[]):
            return how.read()

    def test_every_sentence_has_its_source(self):
        """A rule or a line of code the page speaks of changed: read it, then put the sentence right."""
        src = how.Sources()
        how.page(self.data(), src, NOW)
        self.assertEqual(src.gone, [])

    def test_a_source_that_is_gone_is_marked_and_ends_the_command_with_1(self):
        with tempfile.TemporaryDirectory() as tmp:
            out, err = os.path.join(tmp, 'page.html'), io.StringIO()
            steps = dict(how.STEPS, commit=('Commit', 'x', 'CLAUDE.md', 'words that are not there'))
            with mock.patch.object(how, 'STEPS', steps), mock.patch.object(how, 'read', return_value=self.data()), \
                    contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(how.main(['--out', out]), 1)
            page = open(out, encoding='utf-8').read()
        self.assertIn('words that are not there', err.getvalue())
        self.assertIn('source changed: CLAUDE.md', page)
        self.assertIn('1 sentence on this page may be out of date', page)

    def test_the_numbers_of_the_status(self):
        s = how.status_facts(STATUS)
        self.assertEqual([n for _, n in s['ladder']], [4, 7, 9, 12, 15])
        self.assertEqual(s['next'], [('Split of X', 1)])
        self.assertEqual(s['blockers'], [('Sketch placed on a face', 30), ('new-code', 20)])
        self.assertEqual(s['wrong'], '3 solids come in twice; the report names them')

    def test_a_status_without_them_leaves_the_parts_out_and_says_so(self):
        d = dict(self.data(), status=how.status_facts('# Status\n'))
        self.assertEqual(len(how.missing(d)), 3)
        page = how.page(d, how.Sources(), NOW)
        self.assertNotIn('How far Fusion can get', page)
        self.assertIn('The plan', page)


if __name__ == '__main__':
    unittest.main()
