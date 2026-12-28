"""The designs of docs/fusion/REFUSALS.md are the ones docs/fusion/refusals/make.py writes."""
import importlib.util
import json
import os
import unittest

HERE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'docs', 'fusion', 'refusals')


class Refusals(unittest.TestCase):
    def test_the_designs_are_the_ones_the_script_writes(self):
        spec = importlib.util.spec_from_file_location('refusals_make', os.path.join(HERE, 'make.py'))
        make = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(make)
        designs = make.designs()
        self.assertEqual(sorted(n + '.json' for n in designs), sorted(f for f in os.listdir(HERE) if f.endswith('.json')))
        for name, d in designs.items():
            with open(os.path.join(HERE, name + '.json')) as f:
                self.assertEqual(json.load(f), json.loads(json.dumps(d)), name)
            self.assertEqual(d['format'], 'solidcraft/101')


if __name__ == '__main__':
    unittest.main()
