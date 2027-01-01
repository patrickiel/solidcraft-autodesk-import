"""tools/fusion_depart.py: one component on its own and what counts as the same bodies (no
SolidCraft needed)."""
import os, sys, unittest
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import fusion_depart


def body(volume, low, high, area=600.0):
    return {'volume_mm3': volume, 'area_mm2': area, 'bbox': {'min': low, 'max': high}}


class Depart(unittest.TestCase):
    def test_a_component_stands_alone_in_its_own_frame(self):
        document = {'format': 'solidcraft/110', 'params': [], 'occurrences': [1],
                    'components': [{'id': 1, 'parent': 0}, {'id': 2, 'parent': 1, 'placement': 5}],
                    'features': [{'id': 1, 'component': 1}, {'id': 2, 'component': 2}, {'id': 3}]}
        one = fusion_depart.alone(document, 2)
        self.assertEqual([f['id'] for f in one['features']], [2])
        self.assertEqual([(c['id'], c['parent']) for c in one['components']], [(2, 0)])
        self.assertNotIn('occurrences', one)
        self.assertEqual(document['components'][1]['parent'], 1)

    def test_the_same_bodies_are_as_many_as_large_and_in_the_same_place(self):
        total = fusion_depart.total
        cube = body(1000.0, [0, 0, 0], [10, 10, 10])
        both = total([cube, body(8.0, [20, 0, 0], [22, 2, 2], 24.0)])
        self.assertEqual(both, (2, 1008.0, 624.0, [0, 0, 0, 22, 10, 10]))
        self.assertTrue(fusion_depart.same(total([cube]), total([body(1000.001, [0, 0, 0], [10, 10, 10])])))
        self.assertFalse(fusion_depart.same(total([cube]), total([body(1000.1, [0, 0, 0], [10, 10, 10])])))
        self.assertFalse(fusion_depart.same(total([cube]), total([body(1000.0, [1, 0, 0], [11, 10, 10])])))
        self.assertFalse(fusion_depart.same(both, total([body(1008.0, [0, 0, 0], [22, 10, 10], 624.0)])))
        self.assertTrue(fusion_depart.same(total([]), total([])))

    def test_a_step_may_keep_bodies_used_up_on_the_way(self):
        cube, half = body(1000.0, [0, 0, 0], [10, 10, 10]), body(500.0, [0, 0, 0], [5, 10, 10])
        self.assertEqual(fusion_depart.beside([cube], [half, cube]), 1)
        self.assertEqual(fusion_depart.beside([cube], [cube]), 0)
        self.assertIsNone(fusion_depart.beside([cube, cube], [half, cube]))
        self.assertIsNone(fusion_depart.beside([], [cube]))


if __name__ == '__main__':
    unittest.main()
