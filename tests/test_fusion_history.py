"""tools/fusion_history.py: the records of a solid blob and their numbers (blobs written here, no
Fusion file needed)."""
import os, struct, sys, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
import fusion_history


def name(*parts):
    return b''.join(bytes((0x0d if k == len(parts) - 1 else 0x0e, len(p))) + p.encode() for k, p in enumerate(parts))


def ref(n):
    return b'\x0c' + struct.pack('<i', n)


def record(parts, *fields):
    return name(*parts) + b''.join(fields) + b'\x11'


TAG = 'generic_tag_attrib_def'


def text(t):
    return bytes((7, len(t))) + t.encode()


def number(*values):
    return b''.join(b'\x04' + struct.pack('<i', v) for v in values)


def blob(*records):
    return b'ASM BinaryFile4' + bytes(16) + b''.join(records) + name('End', 'of', 'ASM', 'data')


class Records(unittest.TestCase):
    def test_a_name_inside_a_record_has_no_number(self):
        b = blob(
            record(['intcurve', 'curve'], b'\x0b\x0f', name('exact_int_cur'), name('nubs'), b'\x10'),
            record(['tcoedge', 'coedge'], name('null_curve'), ref(0)),
            record(['plane', 'surface']),
            record(['face'], ref(4), ref(2)),
            record(['ATTRIB_CUSTOM', 'attrib'], ref(-1), number(-1), ref(-1), ref(-1), ref(3), text(TAG), number(3, 3, -1),
                   text(TAG + ' '), number(1, 1), text('4'), number(0, 1, 301, 0)))
        recs = fusion_history.blob_records(b)
        self.assertEqual([r[0] for r in recs], ['intcurve-curve', 'tcoedge-coedge', 'plane-surface', 'face', 'ATTRIB_CUSTOM-attrib'])
        self.assertEqual(recs[0][1], [('m', 0x0b), ('m', 0x0f), ('n', 'exact_int_cur'), ('n', 'nubs'), ('m', 0x10)])
        self.assertEqual(recs[1][1], [('n', 'null_curve'), ('r', 0)])
        self.assertEqual(fusion_history.tagged_faces(recs), [(3, [('4', [301])], ('plane-surface', []))])

    def test_a_marker_is_not_closed(self):
        b = blob(record(['face'], ref(-1)), name('Begin', 'of', 'ASM', 'History', 'Data'), record(['history_stream'], number(1)))
        self.assertEqual([r[0] for r in fusion_history.blob_records(b)], ['face', 'Begin-of-ASM-History-Data', 'history_stream'])


if __name__ == '__main__':
    unittest.main()
