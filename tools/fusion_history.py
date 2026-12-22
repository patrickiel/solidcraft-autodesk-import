#!/usr/bin/env python3
"""What a Fusion design's streams say about its history, as docs/fusion/FORMAT.md "The history" reads it:
the features in order, the parameters, each sketch's placement, points, lines and circles, each
extrude's header, each extrude's profile (outlines and regions as loops of curve pieces), each
fillet's edge sets (lead bytes, parameters, and each edge as the selection's copy has it), each
chamfer's header and sets (kind, parameters, edges and the picks that are no edges), and each hole
(tap kind, shape, placement, points, plane, parameters by role, what follows the tip angle);
with --combines each Combine (operation, keep tools, new component, its tools and its target
down to the body records, their bodies and the features that made them); with --faces the
face each extrude starts from or goes to (the selection, its recipe's entries of tags, and
every face of the file's solid blobs that carries the tags of the first entry, with its
surface).

    python3 -I tools/fusion_history.py FILE.f3d [--features] [--parameters] [--sketches] [--extrudes] [--profiles] [--fillets] [--chamfers] [--holes] [--combines] [--base-features] [--faces]

Without a choice it prints all eight. For studying the bytes only: the importer reads none of this.
A record this reader cannot follow is printed as `unread` with its reason, never left out.
"""
import os
import re
import struct
import sys
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fusion_design import Design, design_folder, s8, s16, u32, u64  # noqa: E402

FEATURES, PARAMETER, ITEM = '2F4C1849', '7A6A3D31', 'D91D429C'
SKETCH_FEATURE, EXTRUDE, PLACEMENT, BODY_RECORD = '8DA771B7', 'DD405BC2', '7B6C3C2D', 'D26351F0'
POINT, LINE, CIRCLE = 'C2CEDAE7', 'DCA267ED', 'F0130424'
PROFILE, SELECTION, PIECES, SKETCH = '2CA5A1CD', '4BD53E5A', '0D57BD2F', '44A64366'
FACES_PROFILE, SPLINE, ELLIPSE = '5662F619', 'D82E012F', 'FF23079A'
OPERATIONS = {4: 'new body', 1: 'join', 2: 'cut', 3: '3 (not proved)'}
ATTRIBUTE = b'IntrinsicMetaTypeuint64'
# Parameter object: (bytes in front of the comment, bytes after the expression, extra text) by class version.
PARAMETER_LAYOUT = {5: (3, 5, 0), 6: (7, 5, 0), 7: (8, 9, 1), 8: (8, 10, 1), 9: (12, 10, 1), 10: (12, 11, 1)}
# Extrude: bytes between the reference to its start object and (operation, sides, c), by class version.
EXTRUDE_LEAD = {5: 0, 6: 1, 7: 1, 8: 2}
FILLET, EDGE_SET, RECIPE, STRAIGHT_EDGE, CIRCULAR_EDGE = 'A07D5F17', '4A557CE2', '7ACC2A03', '50AEE8B4', 'B0B3FA59'
# Edge set: bytes in front of the reference to its edges, by class version.
EDGE_SET_LEAD = {3: 6, 4: 7, 6: 7, 7: 7, 9: 8, 10: 10}
# Selection of an edge: zero bytes in front of the reference to its recipe, by class version.
EDGE_SELECTION_LEAD = {2: 3, 3: 4}
CHAMFER, CHAMFER_SET = 'F757D611', '0D383DB2'
CHAMFER_KINDS = {1: 'equal distance', 2: 'two distances', 3: 'distance and angle'}


def f64s(d, p, n):
    return struct.unpack_from('<%dd' % n, d, p)


def versions(D):
    return {g[:8]: v for g, b, v, m, ids in D.meta['classes']}


def after_attributes(d):
    return d.rfind(ATTRIBUTE) + len(ATTRIBUTE) + 8


def feature_list(D):
    """The features in order: the one list (2F4C1849) that holds any."""
    for i in D.of(FEATURES):
        d = D.obj[i]
        _, p = s8(d, 15)
        _, _, p = D.ref(d, p + 2)
        n = u32(d, p)
        p += 4
        out = []
        for _ in range(n):
            f, _, p = D.ref(d, p)
            out.append(f)
        if out:
            return out
    return []


def feature_name(d):
    """(kind name, number, the user's name) from `ff ff ff ff`-free search: the s16 kind name is the last
    s16 followed by a u64 number and an s16."""
    best = None
    for p in range(19, len(d) - 16):
        n = u32(d, p)
        if not 3 <= n <= 40 or p + 4 + 2 * n + 12 > len(d):
            continue
        raw = d[p + 4:p + 4 + 2 * n]
        try:
            text = raw.decode('utf-16-le')
        except UnicodeDecodeError:
            continue
        if not all(c.isalpha() or c == ' ' for c in text):
            continue
        q = p + 4 + 2 * n
        number = u64(d, q)
        m = u32(d, q + 8)
        if number < 100000 and q + 12 + 2 * m <= len(d):
            try:
                best = (text, number, d[q + 12:q + 12 + 2 * m].decode('utf-16-le'))
            except UnicodeDecodeError:
                pass
    return best


def parameter(D, d, layout):
    lead, mid, extra = layout
    _, p = s8(d, 15)
    p += lead
    comment, p = s16(d, p)
    number = u32(d, p)
    p += 4
    item, _, p = D.ref(d, p)
    expression, p = s16(d, p)
    p += mid
    role, p = s16(d, p)
    if extra:
        _, p = s16(d, p)
    unit, p = s16(d, p)
    name, p = s16(d, p)
    value = f64s(d, p, 1)[0]
    p += 9
    _, _, p = D.ref(d, p)
    if p != len(d) or not name:
        raise ValueError('layout does not end at the object end')
    return dict(name=name, expression=expression, value=value, unit=unit, role=role, comment=comment,
                number=number, item=item)


def parameters(D):
    layout = PARAMETER_LAYOUT.get(versions(D).get(PARAMETER))
    for i in D.of(PARAMETER):
        try:
            if layout is None:
                raise ValueError('class version %s' % versions(D).get(PARAMETER))
            yield i, parameter(D, D.obj[i], layout)
        except Exception as e:  # a layout not in the table
            yield i, dict(unread=repr(e))


def placement(D, feature):
    """The 16 f64 of the sketch's placement (row-major), None when the object holds none (the identity)."""
    for r in D.refs(feature):
        if D.cls.get(r, '').startswith(PLACEMENT):
            d = D.obj[r]
            for p in range(19, min(len(d) - 128, 90)):
                m = f64s(d, p, 16)
                if m[12:16] == (0, 0, 0, 1) and all(
                        abs(sum(m[4 * k + a] * m[4 * k + b] for k in range(3)) - (a == b)) < 1e-9
                        for a in range(3) for b in range(3)):
                    return m
    return None


def point(D, d):
    p = after_attributes(d)
    _, _, p = D.ref(d, p)
    return f64s(d, p + 8, 3)


def line(D, d, version):
    p = after_attributes(d)
    n = 12 if version >= 2 else 9
    v = f64s(d, p, n)
    p += 8 * n
    end, _, p = D.ref(d, p)
    start, _, p = D.ref(d, p)
    return v, start, end


def circle(D, d):
    p = after_attributes(d)
    v = f64s(d, p, 12)
    centre, _, p = D.ref(d, p + 96)
    return v, centre


def named_values(d, p):
    """The named values an extrude's header begins with (FORMAT.md "Extrude")."""
    out, n, p = {}, u32(d, p), p + 4
    for _ in range(n):
        name, p = s8(d, p)
        kind, p = s8(d, p)
        if kind == 'IntrinsicMetaTypebool':
            out[name], p = d[p], p + 1
        elif kind == 'IntrinsicMetaTypeIString':
            out[name], p = s16(d, p)
        elif kind == 'EA46307F-1FD6-4B11-9C97-353B74F5E413':  # a colour
            out[name] = [round(255 * x) for x in struct.unpack_from('<4f', d, p)]
            if d[p + 16:p + 22] != bytes((0, 1, 0, 0, 0, 0)):
                raise ValueError('colour')
            p += 22
            for _ in range(4):
                _, p = s16(d, p)
            p += 4
        else:
            raise ValueError('named value of type ' + kind)
    return out, p


def extrude(D, i, roles, version):
    """An extrude's header, field by field (FORMAT.md "Extrude")."""
    d = D.obj[i]
    out = dict(parameters=[roles[r] for r in dict.fromkeys(D.refs(i)) if r in roles],
               body_records=sum(1 for b in D.of(BODY_RECORD) if i in D.refs(b)))
    role = lambda t: None if t is None else roles[t][0] if t in roles else D.cls.get(t, '?')[:8]
    try:
        p = 19
        if d[p] != 0 or d[p + 1] not in (0, 1) or version not in EXTRUDE_LEAD:
            raise ValueError('lead')
        named, p = d[p + 1], p + 2
        if named:
            out['named values'], p = named_values(d, p)
        t, _, p = D.ref(d, p)
        out['start object'] = t
        p += EXTRUDE_LEAD[version]
        a, b, c = struct.unpack_from('<III', d, p)
        if not (1 <= a <= 4 and 1 <= b <= 3 and c <= 2):
            raise ValueError('a, b, c')
        out['operation'], out['sides'], out['c'] = a, b, c
        out['P'], out['Q'], start = d[p + 12], d[p + 13], u32(d, p + 14)
        out['start'] = {0: "the profile's plane", 1: 'an offset', 2: 'an object'}.get(start, 'unread: %d' % start)
        out['direction'] = f64s(d, p + 18, 3)
        if abs(sum(x * x for x in out['direction']) - 1) > 1e-9:
            raise ValueError('direction')
        p += 42
        for k in ('offset', 'second distance', 'distance', None, 'second object', 'taper', 'object'):
            t, _, p = D.ref(d, p)
            if k and t is not None:
                out[k] = role(t) if k not in ('second object', 'object') else t
        extents = {0: 'none', 1: 'a distance', 2: 'to an object', 4: 'all'}
        out['extent'] = extents.get(u32(d, p), 'unread: %d' % u32(d, p))
        t, _, p = D.ref(d, p + 4)
        out['second extent'] = extents.get(u32(d, p + 8), 'unread: %d' % u32(d, p + 8))
        t, _, p = D.ref(d, p + 18)
        m = u32(d, p + 1)
        if b == 3:
            out['symmetric'] = {1: 'the distance is the whole length',
                                2: 'the distance is each side'}.get(m, 'unread: %d' % m)
    except Exception as e:
        out['unread'] = repr(e)
    return out


def curve_id(d):
    """An entity's `crv_primary_id`, None when it has none."""
    p = d.find(b'crv_primary_id')
    p = d.find(ATTRIBUTE, p) if p >= 0 else -1
    return u64(d, p + len(ATTRIBUTE)) if p >= 0 else None


def selection_sketch(d):
    """The object id of the sketch a profile's selection names: the number that ends its s16 of digits."""
    for m in re.finditer(rb'(?s)(.)\x00\x00\x00((?:[0-9_]\x00)+)', d):
        if 2 * m.group(1)[0] == len(m.group(2)):
            return int(m.group(2).decode('utf-16-le').split('_')[-1])
    return None


def pieces(D, d):
    """A pieces object -> (selection, entries, bytes left); an entry = (outline, regions); an outline or a
    region = [(outer flag, [(kind, curve, secondary, sense, piece, pieces)])]."""
    _, p = s8(d, 15)
    assert d[p:p + 2] == b'\0\0', d[p:p + 2].hex()
    sel, _, p = D.ref(d, p + 2)

    def loops_at(p):
        n = u32(d, p)
        p += 4
        loops = []
        for _ in range(n):
            k = u32(d, p)
            p += 4
            assert k < 100000, k
            recs = []
            for _ in range(k):
                kind, cid, sec, sense, piece, count, zero = struct.unpack_from('<IQQIIIQ', d, p)
                assert kind < 16 and zero == 0 and sense in (0, 1) and 1 <= piece <= count, (
                    kind, sense, piece, count, zero)
                recs.append((kind, cid, sec, sense, piece, count))
                p += 40
            assert d[p] in (0, 1), d[p]
            loops.append((d[p], recs))
            p += 1
        return loops, p

    entries = []
    n = u32(d, p)
    p += 4
    for _ in range(n):
        outline, p = loops_at(p)
        m = u32(d, p)
        p += 4
        regions = []
        for _ in range(m):
            r, p = loops_at(p)
            regions.append(r)
        entries.append((outline, regions))
    return sel, entries, len(d) - p


def profiles(D, extrude_id):
    """Print the profile of one extrude."""
    curves = {}
    for g, word in ((LINE, 'line'), (CIRCLE, 'circle'), (SPLINE, 'spline'), (ELLIPSE, 'ellipse')):
        for i in D.of(g):
            c = curve_id(D.obj[i])
            if c is not None:
                curves[(D.last_ref(D.obj[i]), c)] = '%s %d' % (word, i)
    own = list(dict.fromkeys(D.refs(extrude_id)))
    faces = [r for r in own if D.cls.get(r, '').startswith(FACES_PROFILE)]
    if faces:
        print('    profile of faces %s: unread' % faces)
    for p in [r for r in own if D.cls.get(r, '').startswith(PROFILE)]:
        for s in [r for r in dict.fromkeys(D.refs(p)) if D.cls.get(r, '').startswith(SELECTION)]:
            sk = selection_sketch(D.obj[s])
            known = D.cls.get(sk, '').startswith(SKETCH)
            for q in [r for r in dict.fromkeys(D.refs(s)) if D.cls.get(r, '').startswith(PIECES)]:
                try:
                    _, entries, left = pieces(D, D.obj[q])
                except Exception as e:
                    print('    pieces %d unread: %r' % (q, e))
                    continue
                print('    pieces %d of sketch %s%s: %d entries%s' % (
                    q, sk, '' if known else ' (not a sketch object)', len(entries),
                    '' if left == 19 else ', %d bytes left (19 expected)' % left))
                for n, (outline, regions) in enumerate(entries):
                    for what, loops in [('outline', outline)] + [('region %d' % k, r) for k, r in enumerate(regions)]:
                        print('      entry %d %s, %d loops' % (n, what, len(loops)))
                        for flag, recs in loops:
                            print('        %s' % ('outer' if flag else 'hole'))
                            for kind, cid, sec, sense, piece, count in recs:
                                print('          curve %-6d %-16s piece %d of %d %s%s%s' % (
                                    cid, curves.get((sk, cid), 'not in the sketch'), piece, count,
                                    'along' if sense else 'against',
                                    '' if kind == 3 else ' kind %d' % kind, ' secondary %d' % sec if sec else ''))


def edge_copies(D, sel, V):
    """The copies of the edge a selection (5662F619) keeps, each (class, object, length, its
    numbers in cm or None)."""
    d = D.obj[sel]
    p = 19 + EDGE_SELECTION_LEAD[V.get(FACES_PROFILE)]
    recipe, _, p = D.ref(d, p)
    if D.cls.get(recipe, '')[:8] != RECIPE or u32(d, p) != 1:
        raise ValueError('no recipe where the layout has it')
    _, p = s16(d, p + 4)
    _, p = s16(d, p)
    two, picked, copies = u32(d, p), u32(d, p + 4), u32(d, p + 8)
    if two != 2 or copies > 1000:
        raise ValueError('counts %d %d %d' % (two, picked, copies))
    p, out = p + 12, []
    for _ in range(copies):
        copy, _, p = D.ref(d, p)
        c, e = D.cls.get(copy, '?')[:8], D.obj[copy]
        n = {STRAIGHT_EDGE: 6, CIRCULAR_EDGE: 12}.get(c)
        out.append((c, copy, len(e), None if n is None or len(e) < 21 + 8 * n + 5 else f64s(e, 21, n)))
    return out


def fillets(D, feats, roles, V):
    for i in D.of(FILLET):
        d = D.obj[i]
        print('  fillet %d %s%s lead %s' % (i, feature_name(d), '' if i in feats else ' (not in the feature list)', d[19:25].hex()))
        p = 21 if d[20] == 0 else 25
        n = u32(d, p)
        p += 4
        for _ in range(n):
            s, _, p = D.ref(d, p)
            sd = D.obj.get(s)
            if sd is None or D.cls.get(s, '')[:8] != EDGE_SET:
                print('    unread: object %s is no edge set' % s)
                break
            v = V.get(EDGE_SET)
            items = [t for t in dict.fromkeys(D.refs(s)) if D.cls.get(t, '')[:8] == ITEM]
            lead = EDGE_SET_LEAD.get(v)
            print('    edge set %d v%s %d bytes lead %s parameters %s' % (
                s, v, len(sd), sd[19:19 + (lead or 10)].hex(' '), [roles.get(t, ('not read',)) for t in items]))
            if lead is None:
                print('      unread: class version')
                continue
            holder, _, q = D.ref(sd, 19 + lead)
            if D.cls.get(holder, '')[:8] != PROFILE:
                print('      no edges where the layout has them; other objects named: %s' % sorted(
                    {D.cls.get(t, '?')[:8] for t in D.refs(s)} - {ITEM}))
                continue
            holder_edges(D, holder, V)


def holder_edges(D, holder, V):
    """Print each edge of a holder (2CA5A1CD) as its selection's copy has it."""
    hd = D.obj[holder]
    q = 21
    for _ in range(u32(hd, q)):
        sel, _, q = D.ref(hd, q + 4) if q == 21 else D.ref(hd, q)
        try:
            copies = edge_copies(D, sel, V)
        except Exception as e:
            print('      selection %d (%s) unread: %r' % (sel, D.cls.get(sel, '?')[:8], e))
            continue
        if not copies:
            print('      selection %d: no copy stored' % sel)
        for c, copy, size, v6 in copies:
            if v6 is None:
                print('      selection %d copy %d class %s %d bytes: not read' % (sel, copy, c, size))
            elif c == STRAIGHT_EDGE:
                print('      selection %d line   start %s vector %s' % (sel, v6[0:3], v6[3:6]))
            else:
                print('      selection %d circle centre %s normal %s reference %s radius %r from %r to %r' % (
                    sel, v6[0:3], v6[3:6], v6[6:9], v6[9], v6[10], v6[11]))


def chamfer(D, i, V):
    """A chamfer (F757D611) -> its header fields and its sets, the same for the two layouts: class
    version 0 holds the one set itself, versions 2 and 3 name sets 0D383DB2."""
    d = D.obj[i]
    v = V.get(CHAMFER)
    p = 19
    if d[p] != 0 or d[p + 1] not in (0, 1):
        raise ValueError('lead %s' % d[p:p + 2].hex())
    p += 2
    if d[p - 1]:
        if u32(d, p):
            raise ValueError('flag 1 without the u32 0')
        p += 4
    out = dict(sets=[])
    if v == 0:
        kind, out['chain'] = u32(d, p), d[p + 4]
        left, _, p = D.ref(d, p + 5)
        right, _, p = D.ref(d, p)
        angle, _, p = D.ref(d, p)
        out['sets'].append(dict(id=None, kind=kind, angle=angle, distance=left, distance2=right, number=None))
    elif v in (2, 3):
        out['one'] = u32(d, p)
        p += 4
        if v == 3:
            out['v3'] = d[p]
            p += 1
        out['chain'] = d[p]
        n = u32(d, p + 1)
        p += 5
        if n > 100000:
            raise ValueError('table of %d picks' % n)
        out['picks'] = [struct.unpack_from('<QH', d, p + 10 * k) for k in range(n)]
        p += 10 * n
        n = u32(d, p)
        p += 4
        if n > 1000:
            raise ValueError('%d sets' % n)
        for _ in range(n):
            s, _, p = D.ref(d, p)
            out['sets'].append(chamfer_set(D, s, V))
    else:
        raise ValueError('class version %s' % v)
    n = u32(d, p)
    p += 4
    if n > 1000:
        raise ValueError('%d holders' % n)
    holders = []
    for _ in range(n):
        h, _, p = D.ref(d, p)
        holders.append(h)
    if v == 0:
        out['sets'][0]['holder'] = holders[0] if len(holders) == 1 else None
    out['holders'] = holders
    guid, p = s16(d, p)
    if len(guid) != 36:
        raise ValueError('no GUID after the holders')
    out['guid'] = guid
    return out


def chamfer_set(D, s, V):
    d = D.obj.get(s)
    if d is None or D.cls.get(s, '')[:8] != CHAMFER_SET:
        raise ValueError('object %s is no chamfer set' % s)
    v = V.get(CHAMFER_SET)
    if v not in (0, 2) or d[19:21] != b'\0\0':
        raise ValueError('set %d: class version %s lead %s' % (s, v, d[19:22].hex()))
    p = 21
    lead = None
    if v == 2:
        lead = d[p]
        p += 1
    first, _, p = D.ref(d, p)
    angle, _, p = D.ref(d, p)
    distance, _, p = D.ref(d, p)
    distance2, _, p = D.ref(d, p)
    kind = u32(d, p)
    holder, _, p = D.ref(d, p + 4)
    holder2, _, p = D.ref(d, p)
    third, _, p = D.ref(d, p)
    return dict(id=s, lead=lead, first=first, kind=kind, angle=angle, distance=distance, distance2=distance2,
                holder=holder, holder2=holder2, third=third, number=u32(d, p), tail=d[p + 4:p + 6].hex())


def chamfers(D, feats, roles, V):
    for i in D.of(CHAMFER):
        d = D.obj[i]
        head = '  chamfer %d %s%s' % (i, feature_name(d), '' if i in feats else ' (not in the feature list)')
        try:
            c = chamfer(D, i, V)
        except Exception as e:
            print('%s unread: %r' % (head, e))
            continue
        print('%s chain byte %d%s%s' % (head, c['chain'], ' picks (number, set) %s' % c['picks'] if 'picks' in c else '',
                                      ''.join(' %s %s' % (k, c[k]) for k in ('one', 'v3') if c.get(k, 1) != 1)))
        for s in c['sets']:
            print('    set %s kind %s (%s)%s distance %s second distance %s angle %s%s' % (
                s['id'] if s['id'] else 'in the chamfer', s['kind'], CHAMFER_KINDS.get(s['kind'], 'not known'),
                ' number %s' % s['number'] if s['number'] is not None else '',
                roles.get(s['distance']), roles.get(s['distance2']), roles.get(s['angle']),
                ''.join(' %s %s' % (k, s[k]) for k in ('lead', 'first', 'third', 'tail') if s.get(k) not in (None, 1, '0000'))))
            for what, h in (('edges', s.get('holder')), ('second holder', s.get('holder2'))):
                if h is None:
                    continue
                if D.cls.get(h, '')[:8] != PROFILE:
                    print('      %s: object %s is no holder' % (what, h))
                    continue
                print('      %s (holder %d)' % (what, h))
                holder_edges(D, h, V)


HOLE, HOLE_POINT, HOLE_PLANE, SKETCH_POINT_PICK, THREAD = '1C037A07', '69EE2FA7', 'F2A7590D', 'CB4F4CC2', '584D9526'
TAP_KINDS = {0: 'simple', 1: 'clearance', 2: 'tapped'}
HOLE_SHAPES = {0: 'simple', 1: 'counterbore', 2: 'countersink'}
HOLE_PLACEMENTS = {0: 'points', 1: 'one point and a second reference to a point', 2: 'a point and distances from edges'}


def hole(D, i, roles):
    """A hole (1C037A07, class versions 3 to 7) as FORMAT.md "Hole" reads it; its tap kind is None when the
    version does not hold it or holds a number that was never set."""
    version = next((v for g, v in D.version.items() if g[:8] == HOLE), None)
    d = D.obj[i]
    if d[19] != 0 or d[20] > 1:
        raise ValueError('lead %s' % d[19:21].hex())
    p, saved = 21, {}
    if d[20]:
        n = u32(d, p)
        p += 4
        for _ in range(n):
            name, p = s8(d, p)
            kind, p = s8(d, p)
            if kind != 'IntrinsicMetaTypedouble':
                raise ValueError('attribute type %s' % kind)
            saved[name] = f64s(d, p, 1)[0]
            p += 8
    tap = None
    if version >= 5:
        tap = u32(d, p) if u32(d, p) in TAP_KINDS else None
        p += 4
    flags = d[p:p + (4 if version >= 4 else 3)].hex()
    one = u32(d, p + len(flags) // 2)
    p += len(flags) // 2 + 4
    texts = []
    for _ in range(4 if version >= 4 else 0):
        t, p = s16(d, p)
        texts.append(t)
    shape, byte, placement, n = u32(d, p), d[p + 4], u32(d, p + 5), u32(d, p + 9)
    p += 13
    if shape not in HOLE_SHAPES or placement not in HOLE_PLACEMENTS or n > 10000:
        raise ValueError('shape %d placement %d count %d' % (shape, placement, n))
    picks = []
    for _ in range(n):
        pick, _, p = D.ref(d, p)
        picks.append((pick, u32(d, p), u32(d, p + 4)))
        p += 8
    named = {}

    def item(what):
        nonlocal p
        named[what], _, p = D.ref(d, p)

    for what in ('cb depth', 'cb diameter', 'cs angle', 'cs diameter'):
        item(what)
    n = u32(d, p)
    p += 4
    if not 1 <= n <= 10000:
        raise ValueError('%d points' % n)
    points = []
    for _ in range(n):
        t, _, p = D.ref(d, p)
        points.append(t)
    for what in ('plane', 'depth', 'diameter', 'bodies changed', 'second point', 'distance 1', 'distance 2',
                 'edge 1', 'edge 2') + (('thread',) if version >= 4 else ()) + ('tip angle',):
        item(what)
    named.setdefault('thread', None)
    for what, g in (('plane', HOLE_PLANE), ('diameter', ITEM), ('tip angle', ITEM)):
        if D.cls.get(named[what], '')[:8] != g:
            raise ValueError('%s is object %s' % (what, named[what]))
    if any(D.cls.get(t, '')[:8] != HOLE_POINT for t in points):
        raise ValueError('a point is no hole point')
    end = d.find(b'\x24\0\0\0', p)
    return dict(saved=saved, tap=tap, flags=flags, one=one, texts=texts, shape=shape, byte=byte, placement=placement,
                picks=picks, points=points, named=named, tail=d[p:end].hex(' ') if 0 <= end - p < 80 else 'not found')


def hole_point(D, t):
    """A hole's point (69EE2FA7): (the point in cm, the u32 after it); where it starts goes by the class version."""
    d = D.obj[t]
    at = {0: 37, 1: 38}.get(next((v for g, v in D.version.items() if g[:8] == HOLE_POINT), None), 42)
    return f64s(d, at, 3), u32(d, at + 24)


def hole_plane(D, t):
    """A hole's plane (F2A7590D): (the u32 in front, a point, the normal, that point's two places in the plane, the
    u32 after them), or the bytes when the normal is no unit vector."""
    d = D.obj[t]
    n = f64s(d, 49, 3)
    if abs(sum(c * c for c in n) - 1) > 1e-9:
        return 'unread: %s' % d[19:101].hex(' ')
    return 'kind %d point %s normal %s at %s number %d' % (u32(d, 21), f64s(d, 25, 3), n, f64s(d, 73, 2), u32(d, 89))


def holes(D, feats, roles, V):
    for i in D.of(HOLE):
        head = '  hole %d %s%s' % (i, feature_name(D.obj[i]), '' if i in feats else ' (not in the feature list)')
        try:
            h = hole(D, i, roles)
        except Exception as e:
            print('%s unread: %r' % (head, e))
            continue
        n = h['named']
        print('%s tap %s, %s, placement %d (%s)%s' % (head, TAP_KINDS.get(h['tap'], 'not said'), HOLE_SHAPES[h['shape']], h['placement'],
                                                    HOLE_PLACEMENTS[h['placement']], ' saved %s' % h['saved'] if h['saved'] else ''))
        print('    flags %s one %d byte %d texts %s' % (h['flags'], h['one'], h['byte'], [t for t in h['texts'] if t]))
        print('    ' + ', '.join('%s %s' % (k, roles.get(n[k], ('not read',))[:3]) for k in (
            'diameter', 'depth', 'tip angle', 'cb diameter', 'cb depth', 'cs diameter', 'cs angle', 'distance 1', 'distance 2')
            if n[k] is not None))
        for t in h['points']:
            print('    point %d at %s number %d' % ((t,) + hole_point(D, t)))
        if n['second point'] is not None:
            s = n['second point']
            print('    second point %d (%s)%s' % (s, D.cls.get(s, '?')[:8], ' at %s' % (hole_point(D, s)[0],) if D.cls.get(s, '')[:8] == HOLE_POINT else ''))
        print('    plane %d: %s' % (n['plane'], hole_plane(D, n['plane'])))
        for k in ('edge 1', 'edge 2'):
            if n[k] is not None:
                print('    %s (holder %d)' % (k, n[k]))
                holder_edges(D, n[k], V)
        if h['picks']:
            print('    sketch points picked (object, number, zero): %s' % h['picks'])
        print('    thread %s, bodies changed %s, after the tip angle: %s' % (n['thread'], n['bodies changed'], h['tail']))


COMBINE, BODY_SELECTION, REMOVE_BODY = '2A94257F', '9716F783', '4A782808'
COMBINE_OPERATIONS = {0: 'join', 1: 'cut', 2: 'intersect'}
NO_GUID = '00000000-0000-0000-0000-000000000000'


def reference_list(D, d, p):
    n = u32(d, p)
    p += 4
    if n > 100000:
        raise ValueError('a count of %d at %d' % (n, p - 4))
    out = []
    for _ in range(n):
        t, _, p = D.ref(d, p)
        out.append(t)
    return out, p


def combine(D, i):
    """A Combine's header: the operation, the references to RemoveBody objects, the bytes
    keep tools and new component, the lists up to its GUID (first: one holder for each
    tool; last: the target's holder; between: body records)."""
    d = D.obj[i]
    if d[19] != 0 or d[20] > 1:
        raise ValueError('lead bytes %s' % d[19:21].hex())
    p = 21
    if d[20]:
        if u32(d, p):
            raise ValueError('%d attributes' % u32(d, p))
        p += 4
    operation = u32(d, p)
    removed, p = reference_list(D, d, p + 4)
    keep, component = d[p], d[p + 1]
    n = u32(d, p + 2)
    p += 6
    if n > 10000:
        raise ValueError('a count of %d' % n)
    earlier = []
    for _ in range(n):
        t, _, p = D.ref(d, p)
        earlier.append((t, u64(d, p)))
        p += 8
    lists = []
    while not (u32(d, p) == 36 and d[p + 5] == 0 and d[p + 4 + 16] == ord('-')):
        l, p = reference_list(D, d, p)
        lists.append(l)
        if len(lists) > 8:
            raise ValueError('more than eight lists')
    guid, p = s16(d, p)
    if len(lists) < 2 or len(lists[-1]) != 1:
        raise ValueError('lists of %s' % [len(l) for l in lists])
    return dict(operation=operation, removed=removed, keep=keep, component=component, earlier=earlier,
                tools=lists[0], records=lists[1:-1], target=lists[-1][0], guid=guid, after=d[p:p + 3].hex())


def body_record(D, r):
    """A body record: the byte pair after its GUID, its body object, the feature that made
    it, its owner."""
    d = D.obj[r]
    wide = u32(d, 21) == 36 and d[26] == 0
    _, p = (s16 if wide else s8)(d, 21)
    pair = d[p:p + 2].hex()
    body, _, p = D.ref(d, p + 2)
    maker, _, p = D.ref(d, p)
    return dict(pair=pair, body=body, maker=maker, owner=D.last_ref(d))


def held_bodies(D, holder):
    """What a holder of bodies names: [(class of the selection, its body records)]."""
    return [(D.cls.get(s, '?')[:8], [r for r in D.refs(s) if D.cls.get(r, '').startswith(BODY_RECORD)])
            for s in D.refs(holder) if D.cls.get(s, '')[:8] in (BODY_SELECTION, '5A1BF548', FACES_PROFILE, SELECTION)]


def combines(D, feats, V):
    names = {f: feature_name(D.obj[f]) for f in feats}

    def record(r):
        try:
            b = body_record(D, r)
        except Exception as e:
            return 'record %d unread: %r' % (r, e)
        m = b['maker']
        return 'record %d (bytes %s, body %s, made by %s %s %r%s, owner %s)' % (
            r, b['pair'], b['body'], D.cls.get(m, '?')[:8], m, names.get(m),
            '' if m in feats else ' not in the feature list', b['owner'])

    def holder(h):
        for k, records in held_bodies(D, h):
            print('      holder %d: selection %s' % (h, k))
            for r in records:
                print('        ' + record(r))

    for i in D.of(COMBINE):
        print('  combine %d %r%s, its item list %s' % (i, feature_name(D.obj[i]), '' if i in feats else ' (not in the feature list)', D.last_ref(D.obj[i])))
        try:
            c = combine(D, i)
        except Exception as e:
            print('    unread: %r' % (e,))
            continue
        print('    operation %s (%s), keep tools %d, new component %d, GUID %s, then %s' % (
            c['operation'], COMBINE_OPERATIONS.get(c['operation'], '?'), c['keep'], c['component'],
            'zero' if c['guid'] == NO_GUID else c['guid'], c['after']))
        if c['removed']:
            print('    first list: %s' % [(t, D.cls.get(t, '?')[:8]) for t in c['removed']])
        if c['earlier']:
            print('    pairs (object, number): %s' % [(t, D.cls.get(t, '?')[:8] if t is not None else None, n) for t, n in c['earlier']])
        print('    tools (%d)' % len(c['tools']))
        for h in c['tools']:
            holder(h)
        print('    target')
        holder(c['target'])
        for k, l in enumerate(c['records']):
            print('    list %d of body records (%d)' % (k + 1, len(l)))
            for r in l:
                print('      ' + record(r))


BASE_FEATURE, BODY_RECORD, BODY, COMPONENT = 'D7015B81', 'D26351F0', 'D3937028', 'C3423E04'
BLOBS = ('74CA4562', '40DCC3F4')            # the blob objects of a .smbh, of a .smb
BUILT = (SKETCH_FEATURE, EXTRUDE, FILLET, CHAMFER)


def blob_records(b):
    """A solid blob's records as (name, tokens), a token (kind, value) (docs/inventor/FORMAT.md
    section 6; FORMAT.md "The solids"). A record ends at its tag 11; a name in front of that (a
    spline's or a curve's kind, in braces or, in a `tcoedge-coedge`, without) is a token `n` of it
    and has no number of its own. Only the markers (`Begin-of-`, `End-of-`) are not closed."""
    wide = b[14:15] == b'8'
    n, q = (8, '<q') if wide else (4, '<i')
    p = 15 + 4 * n
    recs, cur, name = [], None, []
    while p < len(b):
        t = b[p]
        p += 1
        if t in (0x04, 0x15, 0x0c):
            tok = ('r' if t == 0x0c else 'i', struct.unpack_from(q, b, p)[0])
            p += n
        elif t == 0x06:
            tok = ('f', struct.unpack_from('<d', b, p)[0])
            p += 8
        elif t in (0x07, 0x08, 0x12, 0x09):
            w = {0x07: 1, 0x08: 2}.get(t, 4)
            l = int.from_bytes(b[p:p + w], 'little')
            tok = ('s', b[p + w:p + w + l].decode('latin1'))
            p += w + l
        elif t in (0x0a, 0x0b, 0x0f, 0x10):
            tok = ('m', t)
        elif t == 0x11:
            if cur is not None:
                recs.append(cur)
                cur = None
            continue
        elif t in (0x0d, 0x0e):
            name.append(b[p + 1:p + 1 + b[p]].decode('latin1'))
            p += 1 + b[p]
            if t == 0x0d:
                full, name = '-'.join(name), []
                if cur is not None and not cur[0].startswith(('Begin-of-', 'End-of-')):
                    cur[1].append(('n', full))
                    continue
                if cur is not None:
                    recs.append(cur)
                cur = (full, [])
                if cur[0].startswith('End-of-'):
                    break
            continue
        elif t in (0x13, 0x14):
            tok = ('v', struct.unpack_from('<3d', b, p))
            p += 24
        elif t == 0x16:
            tok = ('v', struct.unpack_from('<2d', b, p))
            p += 16
        elif t == 0x17:
            tok = ('i', struct.unpack_from('<q', b, p)[0])
            p += 8
        else:
            raise ValueError('tag %02x at %d' % (t, p - 1))
        if cur is not None:
            cur[1].append(tok)
    return recs


def tagged_faces(recs):
    """Each face of a blob that carries tag attributes: (record number, its tags as (text,
    ids), its surface record) (FORMAT.md "The face a selection names")."""
    tags = {}
    for name, t in recs:
        if name == 'ATTRIB_CUSTOM-attrib' and len(t) > 5 and t[5] == ('s', 'generic_tag_attrib_def'):
            try:
                i = next(k for k, x in enumerate(t) if x == ('s', 'generic_tag_attrib_def '))
                count, i = t[i + 1][1], i + 2
                for _ in range(count):
                    k = t[i + 3][1]
                    tags.setdefault(t[4][1], []).append((t[i + 1][1], [t[i + 4 + j][1] for j in range(k)]))
                    i += 5 + k
            except (StopIteration, IndexError, TypeError):
                tags.setdefault(t[4][1], []).append(('unread', []))
    out = []
    for n, (name, t) in enumerate(recs):
        if name == 'face' and n in tags:
            surface = next((recs[x[1]] for x in t if x[0] == 'r' and 0 <= x[1] < len(recs)
                            and recs[x[1]][0].endswith('surface')), ('none', []))
            out.append((n, tags[n], surface))
    return out


def recipe(D, i):
    """A recipe's entries, each a list of tags (text, ids), and its name."""
    d = D.obj[i]
    p = 21
    _, _, n = struct.unpack_from('<III', d, p)
    p += 12
    entries = []
    for _ in range(n):
        k = u32(d, p)
        p += 4
        entry = []
        for _ in range(k):
            l = u32(d, p)
            text = d[p + 4:p + 4 + l].decode('latin1')
            p += 4 + l
            m = u32(d, p + 4)
            entry.append((text, list(struct.unpack_from('<%di' % m, d, p + 8))))
            p += 12 + 4 * m
        entries.append(entry)
    name, p = s8(d, p + 4)
    return entries, name


def faces(D, zf, feats, roles, V):
    """The object each extrude starts from or goes to, down to the stored faces of its tags."""
    stored = []
    for n in zf.namelist():
        if n.endswith(('.smb', '.smbh')):
            try:
                stored += [(os.path.basename(n),) + f for f in tagged_faces(blob_records(zf.read(n)))]
            except Exception as e:
                print('  blob %s unread: %r' % (os.path.basename(n), e))
    print('  %d faces with tags in the solid blobs' % len(stored))
    for i in D.of(EXTRUDE):
        e = extrude(D, i, roles, V.get(EXTRUDE))
        for use, holder in (('from', e.get('start object')), ('to', e.get('object')), ('second side to', e.get('second object'))):
            if holder is None:
                continue
            print('  extrude %d %s %s: holder %d' % (i, feature_name(D.obj[i]), use, holder))
            for s in dict.fromkeys(r for r in D.refs(holder) if D.cls.get(r, '')[:8] not in (EXTRUDE, '2DF7DA30', '5FBE538E', '6CCF41D5', '3A6D1E62', '23FD63FB')):
                refs = list(dict.fromkeys(D.refs(s)))
                print('    selection %d class %s, body records %s' % (s, D.cls[s][:8], [r for r in refs if D.cls[r][:8] == BODY_RECORD]))
                for r in refs:
                    if D.cls[r][:8] != RECIPE:
                        continue
                    try:
                        entries, name = recipe(D, r)
                    except Exception as x:
                        print('      recipe %d unread: %r' % (r, x))
                        continue
                    print('      recipe %d %s: %s' % (r, name, entries))
                    first = entries[0] if entries else []
                    for blob, n, tags, (kind, t) in stored:
                        if len(tags) == len(first) and all(x in tags for x in first):
                            print('      %s face #%d %s %s' % (blob, n, kind, ' '.join(
                                '(%s)' % ' '.join('%.9g' % c for c in x[1]) for x in t if x[0] == 'v')))


def body_tag(d):
    """The tag text of a body object: null, BASEFEAT_DM_BODY_REF (the timeline's body of
    a base feature), BASEFEAT_PM_BODY_REF (the base feature's own)."""
    m = re.search(rb'[A-Z]+_[A-Z]+_[A-Z]+_REF|null', d[19:120])
    return m.group().decode() if m else '?'


def base_features(D, feats):
    """Prints each base feature's bodies and the design's case: (a) base features only,
    (b) then only kinds that are built, (c) other kinds follow."""
    where = {}
    for g in BLOBS:
        for i in D.of(g):
            try:
                b = D.blob(i)
            except Exception:
                continue
            for key, body in b['bodies']:
                where[body] = (b['file'].rsplit('.', 1)[-1], key)
    listed = lambda kind: {b for b, w in where.items() if w[0] == kind}
    kinds = [D.cls.get(f, '?')[:8] for f in feats]
    base = [f for f, g in zip(feats, kinds) if g == BASE_FEATURE]
    timeline, own = set(), set()
    for f in base:
        records = [r for r in D.refs(f) if D.cls.get(r, '').startswith(BODY_RECORD)]
        named = [b for r in records for b in D.refs(r) if D.cls.get(b, '').startswith(BODY)]
        bodies = [b for b in dict.fromkeys(D.refs(f)) if D.cls.get(b, '').startswith(BODY)]
        timeline.update(named)
        own.update(b for b in bodies if body_tag(D.obj[b]) == 'BASEFEAT_PM_BODY_REF')
        print('  base feature %d: %d body records' % (f, len(records)))
        for b in bodies:
            print('    body %-8d %-22s %s%s' % (b, body_tag(D.obj[b]), '%s key %d' % where[b] if b in where else 'in no list', '  (its body record)' if b in named else ''))
    case = 'none' if not base else 'a: base features only' if len(base) == len(feats) else \
        'b: then only sketches, extrudes, fillets, chamfers' if all(g in BUILT + (BASE_FEATURE,) for g in kinds) else 'c: other kinds follow'
    print('  case %s; components %d; the .smbh lists the base features\' timeline bodies: %s; the .smb lists their own bodies: %s' % (
        case, len(D.of(COMPONENT)), listed('smbh') == timeline, listed('smb') == own))


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    want = {a[2:] for a in sys.argv[1:] if a.startswith('--')} or {'features', 'parameters', 'sketches', 'extrudes', 'profiles', 'fillets', 'chamfers', 'holes'}
    if len(args) != 1:
        sys.exit(__doc__)
    zf = zipfile.ZipFile(args[0])
    folder = design_folder(zf)
    if not folder:
        sys.exit('no design folder')
    D = Design(zf, folder)
    V = versions(D)
    print('stream version %s, %d objects' % (D.stream, len(D.obj)))
    feats = feature_list(D)
    if 'features' in want:
        print('\nfeatures (%d)' % len(feats))
        for n, f in enumerate(feats):
            g = D.cls.get(f, '?')[:8]
            print('  %3d  %-9s v%-2s object %-8d %s' % (n, g, V.get(g), f, feature_name(D.obj[f])))
    if 'base-features' in want:
        print('\nbase features')
        base_features(D, feats)
    roles = {}
    rows = list(parameters(D))
    for i, r in rows:
        if r.get('item') is not None:
            roles[r['item']] = (r['role'], r['expression'], r['value'])
    if 'parameters' in want:
        print('\nparameters (%d, class version %s)' % (len(rows), V.get(PARAMETER)))
        for i, r in rows:
            if 'unread' in r:
                print('  object %d unread: %s' % (i, r['unread']))
            else:
                print('  %-22s = %-28r value %-22r unit %-5r role %-22r item %s%s' % (
                    r['name'], r['expression'], r['value'], r['unit'], r['role'], r['item'],
                    '  comment %r' % r['comment'] if r['comment'] else ''))
    if 'sketches' in want:
        print('\nsketches')
        for f in D.of(SKETCH_FEATURE):
            m = placement(D, f)
            print('  sketch feature %d placement %s' % (f, 'identity (none stored)' if m is None else
                                                      'origin %s x %s y %s' % ((m[3], m[7], m[11]), (m[0], m[4], m[8]), (m[1], m[5], m[9]))))
        print('  entities of all sketches of the design (cm, sketch coordinates)')
        for i in D.of(POINT):
            try:
                print('  point  %-8d %s' % (i, point(D, D.obj[i])))
            except Exception as e:
                print('  point  %-8d unread: %r' % (i, e))
        for i in D.of(LINE):
            try:
                v, s, e = line(D, D.obj[i], V[LINE])
                print('  line   %-8d start %s vector %s points %s -> %s' % (i, v[0:3], v[3:6], s, e))
            except Exception as e:
                print('  line   %-8d unread: %r' % (i, e))
        for i in D.of(CIRCLE):
            try:
                v, c = circle(D, D.obj[i])
                print('  circle %-8d centre %s normal %s reference %s radius %r from %r to %r centre point %s' % (
                    i, v[0:3], v[3:6], v[6:9], v[9], v[10], v[11], c))
            except Exception as e:
                print('  circle %-8d unread: %r' % (i, e))
    if 'extrudes' in want:
        print('\nextrudes (class version %s)' % V.get(EXTRUDE))
        for i in D.of(EXTRUDE):
            e = extrude(D, i, roles, V.get(EXTRUDE))
            if 'operation' in e:
                e['operation'] = OPERATIONS[e['operation']]
            print('  extrude %d %s' % (i, e))
    if 'profiles' in want:
        print('\nprofiles (a piece: the curve cut by the other curves of its loop, numbered along it; '
              'material to the right)')
        for i in D.of(EXTRUDE):
            print('  extrude %d%s' % (i, '' if i in feats else ' (not in the feature list)'))
            profiles(D, i)
    if 'fillets' in want:
        print('\nfillets (class version %s; lengths in cm, the component\'s coordinates)' % V.get(FILLET))
        fillets(D, feats, roles, V)
    if 'chamfers' in want:
        print('\nchamfers (class version %s; lengths in cm, the component\'s coordinates)' % V.get(CHAMFER))
        chamfers(D, feats, roles, V)
    if 'holes' in want:
        print('\nholes (class version %s; lengths in cm, the component\'s coordinates)' % V.get(HOLE))
        holes(D, feats, roles, V)
    if 'combines' in want:
        print('\ncombines (class version %s)' % V.get(COMBINE))
        combines(D, feats, V)
    if 'faces' in want:
        print('\nfaces extrudes start from or go to (lengths in cm, the component\'s coordinates)')
        faces(D, zf, feats, roles, V)


if __name__ == '__main__':
    main()
