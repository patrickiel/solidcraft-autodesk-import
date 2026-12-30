"""The parameter names SolidCraft keeps for itself, asked of SolidCraft: a part with one of
them would not rebuild (`le`, a function since a later release, cost 22 parts of the corpus)."""

import itertools
import json
import os
import re
import shutil
import string
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
import autodesk2sc  # noqa: E402

SOURCE = os.path.join(ROOT, 'crates', 'autodesk-core', 'src', 'names.rs')


def kept():
    """The list of both importers."""
    with open(SOURCE, encoding='utf-8') as f:
        body = re.search(r'pub const RESERVED_NAMES: &\[&str\] = &\[(.*?)\];', f.read(), re.S).group(1)
    return re.findall(r'"(\w+)"', body)


def ask(commands):
    """What SolidCraft replies: the results, and the error that ended the script."""
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, 'names.json')
        with open(path, 'w', encoding='utf-8') as f:
            json.dump(commands, f)
        run = subprocess.run([autodesk2sc.CLI, 'run', path, '--results', '--allow-errors'],
                             capture_output=True, text=True, timeout=120)
    reply = json.loads(run.stdout)
    return (reply, None) if isinstance(reply, list) else (reply['results'], reply['error'])


def add(name):
    return {'command': 'parameters.add', 'params': {'name': name, 'expression': '1 mm'}}


@unittest.skipUnless(shutil.which(autodesk2sc.CLI), 'needs solidcraft-cli')
class KeptNames(unittest.TestCase):
    def test_every_function_and_constant_is_in_the_list(self):
        results, error = ask([{'command': 'parameters.complete', 'params': {'prefix': ''}}])
        self.assertIsNone(error)
        names = {s['text'].rstrip('(') for s in results[0]['suggestions']}
        self.assertIn('sqrt', names)
        self.assertEqual(names - set(kept()), set())

    def test_every_other_short_name_is_taken(self):
        # units are not suggested without a prefix: all names of one and two letters are tried
        letters = string.ascii_letters
        names = [*letters, *map(''.join, itertools.product(letters, repeat=2))]
        _, error = ask([add(n) for n in names if n not in set(kept())])
        self.assertIsNone(error)

    def test_a_name_of_the_list_is_refused(self):
        for name in ('le', 'g', 'PI'):
            self.assertIn(name, kept())
            _, error = ask([add(name)])
            self.assertIn('cannot be a parameter name', error['error'])


if __name__ == '__main__':
    unittest.main()
