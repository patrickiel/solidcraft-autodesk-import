#!/usr/bin/env python3
"""Writes the designs of docs/fusion/REFUSALS.md: small designs of our own (no byte, name or
number of a third-party file) that show what SolidCraft refuses, each beside a design of the
same solid built another way where one shows that the feature is possible.

    python3 docs/fusion/refusals/make.py        # writes NAME.json beside this file

Each file is a design document SolidCraft opens: solidcraft-cli eval NAME.json --quiet
"""
import json
import math
import os

XZ = {'type': 'custom', 'plane': {'origin': [0.0, 0.0, 0.0], 'x_dir': [1.0, 0.0, 0.0], 'y_dir': [0.0, 0.0, 1.0]}}
XY = {'type': 'origin', 'name': 'XY'}


def sketch(id_, plane, points, curves):
    """A sketch of fixed points and of curves between them: ('line', a, b), ('arc', centre, a,
    b) counter-clockwise from a to b, ('circle', centre, radius), ('conic', a, b, apex, rho);
    points are numbered from 1 (0 is the origin)."""
    pts = [{'id': 'origin', 'pos': [0.0, 0.0], 'fixed': True}] + [{'id': 'p%d' % (i + 1), 'pos': list(p), 'fixed': True} for i, p in enumerate(points)]
    out = []
    for i, c in enumerate(curves):
        one = {'id': 'k%d' % (i + 1), 'construction': False, 'type': c[0]}
        if c[0] == 'line':
            one.update(a=c[1], b=c[2])
        elif c[0] == 'arc':
            one.update(c=c[1], a=c[2], b=c[3])
        elif c[0] == 'conic':
            one.update(a=c[1], b=c[2], apex=c[3], rho=c[4])
        else:
            one.update(c=c[1], r=c[2])
        out.append(one)
    return {'type': 'sketch', 'id': id_, 'name': 'Sketch%d' % id_, 'plane': plane, 'sketch': {'points': pts, 'curves': out, 'constraints': []}, 'component': 2}


def extrude(id_, sketch_, inside, distance, operation='new_body', direction='positive'):
    return {'type': 'extrude', 'id': id_, 'name': 'Extrude%d' % id_, 'sketch': sketch_, 'profiles': {'type': 'points', 'points': [list(p) for p in inside]},
            'extent': {'distance': distance, 'convention': 'total_distance', 'direction': direction}, 'operation': operation, 'component': 2}


def revolve(id_, sketch_, inside):
    return {'type': 'revolve', 'id': id_, 'name': 'Revolve%d' % id_, 'sketch': sketch_, 'profiles': {'type': 'points', 'points': [list(p) for p in inside]},
            'axis': {'type': 'line', 'origin': [0.0, 0.0, 0.0], 'dir': [0.0, 0.0, 1.0]}, 'angle': '360 deg', 'convention': 'sketch_normal', 'operation': 'new_body', 'component': 2}


def blend(kind, id_, edges, size):
    return {'type': kind, 'id': id_, 'name': '%s%d' % (kind.capitalize(), id_), 'edges': [list(e) for e in edges], 'radius' if kind == 'fillet' else 'distance': size, 'component': 2}


def drilled(id_, at, diameter, depth):
    """A hole straight down from `at`, its depth measured from there."""
    return {'type': 'hole', 'id': id_, 'name': 'Hole%d' % id_, 'position': list(at), 'direction': [0.0, 0.0, -1.0], 'diameter': diameter, 'hole': {'type': 'simple'},
            'depth': depth, 'measure_from': 'position', 'component': 2}


def block_with_a_sliver(width, off):
    """STEP of a block of 20 x 10 x 5 mm whose top has a strip `width` mm wide along its
    middle. The strip's surface is a flat spline patch as large as the strip and `off` mm
    beside it, as a spline fitted within a tolerance lies beside its face's own edges."""
    out = []

    def add(text):
        out.append(text)
        return '#%d' % len(out)

    def numbers(kind, values):
        return add("%s('',(%s))" % (kind, ','.join(repr(float(v)) for v in values)))

    def placed(at, z, x):
        return add("AXIS2_PLACEMENT_3D('',%s,%s,%s)" % (numbers('CARTESIAN_POINT', at), numbers('DIRECTION', z), numbers('DIRECTION', x)))

    # the corners of either end (x = 0 and 20): around the bottom, then along the top
    ring = {'a': (0, 0), 'b': (10, 0), 'c': (10, 5), 'd': (5 + width, 5), 'e': (5, 5), 'f': (0, 5)}
    at = {n + str(k): (20 * k,) + yz for k in (0, 1) for n, yz in ring.items()}
    corner = {n: add("VERTEX_POINT('',%s)" % numbers('CARTESIAN_POINT', p)) for n, p in at.items()}
    edges = {}

    def edge(a, b):
        if (b, a) in edges:
            return edges[b, a], '.F.'
        if (a, b) not in edges:
            way = [q - p for p, q in zip(at[a], at[b])]
            line = (numbers('CARTESIAN_POINT', at[a]), numbers('DIRECTION', [w / math.hypot(*way) for w in way]))
            edges[a, b] = add("EDGE_CURVE('',%s,%s,%s,.T.)" % (corner[a], corner[b], add("LINE('',%s,%s)" % (line[0], add("VECTOR('',%s,1.)" % line[1])))))
        return edges[a, b], '.T.'

    def face(names, surface):
        loop = names.split()
        used = [add("ORIENTED_EDGE('',*,*,%s,%s)" % edge(a, b)) for a, b in zip(loop, loop[1:] + loop[:1])]
        bound = add("FACE_OUTER_BOUND('',%s,.T.)" % add("EDGE_LOOP('',(%s))" % ','.join(used)))
        return add("ADVANCED_FACE('',(%s),%s,.T.)" % (bound, surface))

    def plane(at, z, x):
        return add("PLANE('',%s)" % placed(at, z, x))

    net = [[numbers('CARTESIAN_POINT', (x, y + off, 5)) for y in (5, 5 + width)] for x in (0, 20)]
    patch = "B_SPLINE_SURFACE_WITH_KNOTS('',1,1,(%s),.UNSPECIFIED.,.F.,.F.,.F.,(2,2),(2,2),(0.,1.),(0.,1.),.UNSPECIFIED.)" % ','.join('(%s)' % ','.join(row) for row in net)
    faces = [face('a1 b1 c1 d1 e1 f1', plane((20, 0, 0), (1, 0, 0), (0, 1, 0))), face('a0 f0 e0 d0 c0 b0', plane((0, 0, 0), (-1, 0, 0), (0, 1, 0))),
             face('a0 a1 f1 f0', plane((0, 0, 0), (0, -1, 0), (1, 0, 0))), face('b1 b0 c0 c1', plane((0, 10, 0), (0, 1, 0), (1, 0, 0))),
             face('a1 a0 b0 b1', plane((0, 0, 0), (0, 0, -1), (1, 0, 0))), face('f0 f1 e1 e0', plane((0, 0, 5), (0, 0, 1), (1, 0, 0))),
             face('d0 d1 c1 c0', plane((0, 0, 5), (0, 0, 1), (1, 0, 0))), face('e0 e1 d1 d0', add(patch))]
    solid = add("MANIFOLD_SOLID_BREP('Tool',%s)" % add("CLOSED_SHELL('',(%s))" % ','.join(faces)))
    mm = add('(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))')
    units = (mm, add('(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))'), add('(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())'))
    near = add("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-06),%s,'distance_accuracy_value','')" % mm)
    context = add("(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((%s))GLOBAL_UNIT_ASSIGNED_CONTEXT((%s,%s,%s))REPRESENTATION_CONTEXT('',''))" % ((near,) + units))
    shape = add("ADVANCED_BREP_SHAPE_REPRESENTATION('',(%s,%s),%s)" % (placed((0, 0, 0), (0, 0, 1), (1, 0, 0)), solid, context))
    app = add("APPLICATION_CONTEXT('automotive design')")
    formation = add("PRODUCT_DEFINITION_FORMATION('','',%s)" % add("PRODUCT('Tool','Tool','',(%s))" % add("PRODUCT_CONTEXT('',%s,'mechanical')" % app)))
    product = add("PRODUCT_DEFINITION('design','',%s,%s)" % (formation, add("PRODUCT_DEFINITION_CONTEXT('part definition',%s,'design')" % app)))
    add('SHAPE_DEFINITION_REPRESENTATION(%s,%s)' % (add("PRODUCT_DEFINITION_SHAPE('','',%s)" % product), shape))
    head = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('Tool','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n"
    return head + ''.join('#%d=%s;\n' % (k + 1, text) for k, text in enumerate(out)) + 'ENDSEC;\nEND-ISO-10303-21;\n'


def design(name, features):
    return {'format': 'solidcraft/110', 'name': name, 'units': 'mm', 'params': [], 'features': features, 'components': [{'id': 2, 'name': name, 'parent': 0}],
            'occurrences': [{'id': 3, 'component': 2, 'parent': 0, 'name': name + ':1', 'grounded': True,
                             'transform': [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]}]}


def designs():
    out = {}
    # 1. A round larger than the cylinder it rolls in: a pin of radius 5 with a conical tip,
    # the edge between them rounded with 20 mm. The round is a piece of a torus that crosses
    # its own axis (centre circle of radius 15 at z = 6, on the far side of the axis); it
    # touches the cylinder at z = 6 and the cone at (45/13, 178/13).
    pin = sketch(4, XZ, [(5, 0), (5, 10), (0, 22)], [('line', 0, 1), ('line', 1, 2), ('line', 2, 3), ('line', 3, 0)])
    out['round-wider-than-cylinder'] = design('round-wider-than-cylinder', [pin, revolve(5, 4, [(2, 5)]), blend('fillet', 6, [(5, 0, 10)], '20 mm')])
    arc = sketch(4, XZ, [(5, 0), (5, 6), (45 / 13, 178 / 13), (0, 22), (-15, 6)],
                 [('line', 0, 1), ('line', 1, 2), ('arc', 5, 2, 3), ('line', 3, 4), ('line', 4, 0)])
    out['round-wider-than-cylinder.possible'] = design('round-wider-than-cylinder.possible', [arc, revolve(5, 4, [(2, 5)])])
    # 2. A round wider than the face above its edge: a boss that stands 0.5 mm out of a
    # block's side, its top edge rounded with 2 mm. The round takes the whole top face of the
    # boss and ends on the block's side.
    block = sketch(4, XY, [(0, 0), (6, 0), (6, 24), (0, 24), (3.5, 4)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 1), ('circle', 5, 3.0)])
    boss = [block, extrude(5, 4, [(1, 12), (3.5, 4), (0.5, 1)], '20 mm'), extrude(6, 4, [(6.25, 4)], '8 mm', 'join')]
    out['round-wider-than-the-face-above'] = design('round-wider-than-the-face-above', boss + [blend('fillet', 7, [(6.5, 4, 8)], '2 mm')])
    out['round-narrower-than-the-face-above'] = design('round-narrower-than-the-face-above', boss + [blend('fillet', 7, [(6.5, 4, 8)], '0.3 mm')])
    # 3. A chamfer whose edge a hole cuts short: a notch with a round wall in a block's side,
    # 6 mm deep, and a hole from that side that takes 0.1 mm off one tip of the notch's floor;
    # the edge between the floor and the round wall chamfered with 2.5 mm. Chamfered before
    # the hole is drilled it is the same solid, and builds.
    top = {'type': 'custom', 'plane': {'origin': [0.0, 0.0, 16.0], 'x_dir': [1.0, 0.0, 0.0], 'y_dir': [0.0, 1.0, 0.0]}}
    side = {'type': 'custom', 'plane': {'origin': [0.0, 0.0, 0.0], 'x_dir': [0.0, 1.0, 0.0], 'y_dir': [0.0, 0.0, 1.0]}}
    base = [sketch(4, XY, [(0, 0), (40, 0), (40, 40), (0, 40)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 1)]), extrude(5, 4, [(20, 20)], '16 mm')]
    notch = [sketch(6, top, [(0, 10), (0, 30), (-2.25, 20)], [('line', 1, 2), ('arc', 3, 1, 2)]), extrude(7, 6, [(4, 20)], '6 mm', 'cut', 'negative')]
    hole = [sketch(8, side, [(7.6, 10)], [('circle', 1, 2.5)]), extrude(9, 8, [(7.6, 10)], '20 mm', 'cut')]
    chamfer = [blend('chamfer', 10, [(8, 20, 10)], '2.5 mm')]
    out['chamfer-on-an-edge-a-hole-cuts-short'] = design('chamfer-on-an-edge-a-hole-cuts-short', base + notch + hole + chamfer)
    out['chamfer-on-an-edge-a-hole-cuts-short.possible'] = design('chamfer-on-an-edge-a-hole-cuts-short.possible', base + notch + chamfer + hole)
    # 4. A round at the foot of a wall that runs from a plate onto the plate's rounded edge:
    # the plate's top face narrows beside the wall from 8 mm to 0.3 mm and its outer edge is
    # rounded with 1 mm, so from x = 27.1 on the wall stands on that round; the foot is
    # rounded with 1.5 mm, picked by one edge or by both pieces (the one on the plate and
    # the one on the round, 0.1125 mm below the plate's top at x = 29).
    plate = sketch(4, XY, [(0, 0), (30, 7.7), (30, 20), (0, 20)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 1)])
    wall = sketch(7, XY, [(0, 8), (30, 8), (30, 20), (0, 20)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 1)])
    k = 7.7 / 30
    gap = (8 - k * 29) / math.sqrt(1 + k * k)
    low = -(1 - math.sqrt(1 - (1 - gap) ** 2))
    foot = [plate, extrude(5, 4, [(15, 10)], '4 mm', direction='negative'), blend('fillet', 6, [(15, 3.85, 0)], '1 mm'), wall, extrude(8, 7, [(15, 14)], '6 mm', 'join')]
    out['round-at-a-foot-onto-a-rounded-edge'] = design('round-at-a-foot-onto-a-rounded-edge', foot + [blend('fillet', 9, [(15, 8, 0)], '1.5 mm')])
    out['round-at-a-foot-onto-a-rounded-edge.both-pieces'] = design('round-at-a-foot-onto-a-rounded-edge.both-pieces', foot + [blend('fillet', 9, [(15, 8, 0), (29, 8, low)], '1.5 mm')])
    # 5. Chamfers that meet at a step on a cylinder wall: a ring (radii 20 and 30) of two
    # sectors of 30 degrees, one 5 mm and one 10 mm high, so the step's riser stands between
    # them; 1 mm on the low sector's inner arc (z = 5) and on the riser's inner edge. Built as
    # a body and a join, the two sectors' walls stay two faces of each cylinder and the
    # chamfers are refused; as one extrude and a cut it is the same solid, and builds. With
    # the step's foot (the concave edge between the low sector's top and the riser) it is
    # refused both ways; the same three edges between planes build.
    def at(r, degrees, *z):
        return (round(r * math.cos(math.radians(degrees)), 9), round(r * math.sin(math.radians(degrees)), 9)) + z
    spokes = [at(30, 0), at(30, 30), at(30, 60)], [('circle', 0, 20.0), ('circle', 0, 30.0), ('line', 0, 1), ('line', 0, 2), ('line', 0, 3)]
    level = {'type': 'custom', 'plane': {'origin': [0.0, 0.0, 5.0], 'x_dir': [1.0, 0.0, 0.0], 'y_dir': [0.0, 1.0, 0.0]}}
    joined = [sketch(4, XY, *spokes), extrude(5, 4, [at(25, 15)], '5 mm'), extrude(6, 4, [at(25, 45)], '10 mm', 'join')]
    cut = [sketch(4, XY, *spokes), extrude(5, 4, [at(25, 15), at(25, 45)], '10 mm'), sketch(6, level, *spokes), extrude(7, 6, [at(25, 15)], '5 mm', 'cut')]
    arc, riser, foot = at(20, 15, 5), at(20, 30, 7.5), at(25, 30, 5)
    out['chamfers-at-a-step-on-a-cylinder'] = design('chamfers-at-a-step-on-a-cylinder', joined + [blend('chamfer', 8, [arc, riser], '1 mm')])
    out['chamfers-at-a-step-on-a-cylinder.possible'] = design('chamfers-at-a-step-on-a-cylinder.possible', cut + [blend('chamfer', 8, [arc, riser], '1 mm')])
    out['chamfers-at-a-step-on-a-cylinder.foot'] = design('chamfers-at-a-step-on-a-cylinder.foot', cut + [blend('chamfer', 8, [arc, riser, foot], '1 mm')])
    stair = sketch(4, XZ, [(0, 0), (30, 0), (30, 10), (20, 10), (20, 5), (0, 5)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 5), ('line', 5, 6), ('line', 6, 1)])
    out['chamfers-at-a-step-on-planes'] = design('chamfers-at-a-step-on-planes', [stair, extrude(5, 4, [(10, 2)], '10 mm', direction='negative'), blend('chamfer', 6, [(10, 0, 5), (20, 0, 7.5), (20, 5, 5)], '1 mm')])
    # Builds, and is not the solid: an extrude of a face with a hole that touches its outer
    # edge at a corner. A plate of 100 x 100 x 5 mm with a square hole standing on its corner
    # at the middle of one side; its top face taken 5 mm further as a body of its own. The
    # same with the hole 1 mm away from the side.
    top = {'type': 'custom', 'plane': {'origin': [50.0, 20.0, 5.0], 'x_dir': [1.0, 0.0, 0.0], 'y_dir': [0.0, 1.0, 0.0]}}
    face = {'type': 'sketch', 'id': 6, 'name': 'Sketch6', 'plane': top, 'component': 2,
            'sketch': {'points': [{'id': 'origin', 'pos': [0.0, 0.0], 'fixed': True}], 'curves': [], 'constraints': [],
                       'links': [{'id': 'j1', 'kind': 'project', 'source': {'type': 'face', 'at': [50.0, 20.0, 5.0], 'body': ''}}]}}
    taken = {**extrude(7, 6, [], '5 mm'), 'profiles': {'type': 'linked_faces', 'links': ['j1']}}
    for name, y in (('face-with-a-hole-at-its-edge', 100), ('face-with-a-hole-near-its-edge', 99)):
        side = [(0, 0), (100, 0), (100, 100), (50, 100), (0, 100)]
        points = side + ([] if y == 100 else [(50, y)]) + [(60, y - 10), (50, y - 20), (40, y - 10)]
        first = 4 if y == 100 else 6
        rest = [len(points) - 2, len(points) - 1, len(points)]
        lines = [(1, 2), (2, 3), (3, 4), (4, 5), (5, 1)] + list(zip([first] + rest, rest + [first]))
        out[name] = design(name, [sketch(4, XY, points, [('line', a, b) for a, b in lines]), extrude(5, 4, [(50, 20)], '5 mm'), face, taken])
    # A join that does not close: a block of 40 x 40 x 10 mm with a slot of 10 x 9 mm through
    # it, filled again by a join whose end stops 0.0000103 mm short of the slot's wall. The gap
    # stays open; at 0.000009 mm it closes.
    def filled(gap):
        block = [(-20, -20), (20, -20), (20, 20), (-20, 20)]
        slot = [(-5, -5), (5, -5), (5, 4), (-5, 4)]
        rest = [(-5, -5 + gap), (5, -5 + gap), (5, 4), (-5, 4)]
        lines = [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 1)]
        return [sketch(4, XY, block, lines), extrude(5, 4, [(0, 0)], '10 mm'), sketch(6, XY, slot, lines), extrude(7, 6, [(0, 0)], '10 mm', 'cut'),
                sketch(8, XY, rest, lines), extrude(9, 8, [(0, 0)], '6 mm', 'join')]
    out['join-that-leaves-a-gap'] = design('join-that-leaves-a-gap', filled(1.03e-5))
    out['join-that-closes-a-gap'] = design('join-that-closes-a-gap', filled(9e-6))
    # 7. A hole whose axis stands in the air in front of a wall and whose rim cuts into it: a
    # floor of 2 mm with a wall of 10 mm on it, the hole 0.3 mm less than its radius from the
    # wall, from the wall's top down to 5 mm, above the floor.
    plate = sketch(4, XZ, [(0, 0), (20, 0), (20, 10), (10, 10), (10, 2), (0, 2)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 5), ('line', 5, 6), ('line', 6, 1)])
    body = [plate, extrude(5, 4, [(15, 5)], '-20 mm')]
    out['hole-beside-a-wall'] = design('hole-beside-a-wall', body + [drilled(6, (8.0, 10.0, 10.0), '4.6 mm', '5 mm')])
    top = {'type': 'custom', 'plane': {'origin': [0.0, 0.0, 10.0], 'x_dir': [1.0, 0.0, 0.0], 'y_dir': [0.0, 1.0, 0.0]}}
    out['hole-beside-a-wall.possible'] = design('hole-beside-a-wall.possible', body + [
        sketch(6, top, [(8, 10)], [('circle', 1, 2.3)]), extrude(7, 6, [(8, 10)], '-5 mm', 'cut', 'positive')])
    # 8. A closed solid with a sliver face (0.001 mm wide) whose spline surface lies 0.0347 mm
    # beside the face's edges, joined to a block. Possible: the same solid with the surface on
    # the edges.
    square = sketch(4, XY, [(0, 0), (20, 0), (20, 10), (0, 10)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 1)])
    for name, off in (('tool-with-a-sliver', 0.0347), ('tool-with-a-sliver.possible', 0.0)):
        tool = {'type': 'import', 'id': 6, 'name': 'Import6', 'file': 'Tool.step', 'step': block_with_a_sliver(0.001, off), 'component': 2, 'body_names': ['Tool']}
        join = {'type': 'combine', 'id': 7, 'name': 'Combine7', 'operation': 'join', 'target': 'Body1', 'tools': ['Tool'], 'keep_tools': False, 'component': 2}
        out[name] = design(name, [square, extrude(5, 4, [(10, 5)], '-3 mm'), tool, join])
    # 9. The region between two circles that cross (radii 10 and 5, 12 mm apart) and a conic
    # from one to the other. With its apex at (10, 5) the conic is tangent to both; 0.01 mm
    # beside that it runs 0.0000058 mm inside the larger circle over the last 0.019 mm before
    # its end, and the region is not found.
    for name, x in (('conic-that-ends-just-inside-a-circle', 9.99), ('conic-that-ends-just-inside-a-circle.possible', 10)):
        corner = sketch(4, XY, [(12, 0), (6, 8), (12, 5), (x, 5)], [('circle', 0, 10.0), ('circle', 1, 5.0), ('conic', 2, 3, 4, 0.5)])
        out[name] = design(name, [corner, extrude(5, 4, [(9.5, 4.5)], '5 mm')])
    # 10. A pattern of a tooth that starts on a cylinder (From Object) and is joined to it: a
    # disc of radius 50, a tooth 8 x 10 mm and 5 mm high, the start face given by its point
    # (14, 48, 10) under the tooth. The copies start level; those of a tooth 10 mm wide start
    # 5 mm above the disc. With the face's name beside the point every copy is the tooth.
    beside = {'type': 'custom', 'plane': {'origin': [0.0, 60.0, 0.0], 'x_dir': [-1.0, 0.0, 0.0], 'y_dir': [0.0, 0.0, 1.0]}}
    around = {'type': 'pattern', 'id': 8, 'name': 'Pattern8', 'features': [7], 'bodies': [],
              'pattern': {'type': 'circular', 'origin': [0.0, 0.0, 0.0], 'axis': [0.0, 0.0, 1.0], 'count': '6', 'angle': '360 deg'}, 'component': 2}
    across = {'type': 'mirror', 'id': 8, 'name': 'Mirror8', 'features': [7], 'bodies': [], 'plane': {'type': 'origin', 'name': 'XZ'}, 'component': 2}
    for end, half, named, copies in (('', 4, False, around), ('.wider', 5, False, around), ('.mirror', 4, False, across), ('.possible', 4, True, around)):
        name = 'pattern-of-a-tooth-on-a-cylinder' + end
        tooth = extrude(7, 6, [(-14, 10)], '5 mm', 'join')
        tooth['extent']['from'] = [14.0, 48.0, 10.0]
        if named:
            tooth['face_names'] = ['F5:side:k1']
        outline = sketch(6, beside, [(-14 - half, 5), (-14 + half, 5), (-14 + half, 15), (-14 - half, 15)], [('line', 1, 2), ('line', 2, 3), ('line', 3, 4), ('line', 4, 1)])
        out[name] = design(name, [sketch(4, XY, [], [('circle', 0, 50.0)]), extrude(5, 4, [(0, 0)], '20 mm'), outline, tooth, copies])
    return out


if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    for name, d in designs().items():
        with open(os.path.join(here, name + '.json'), 'w') as f:
            json.dump(d, f, indent=1)
            f.write('\n')
