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
    b) counter-clockwise from a to b, ('circle', centre, radius); points are numbered from 1
    (0 is the origin)."""
    pts = [{'id': 'origin', 'pos': [0.0, 0.0], 'fixed': True}] + [{'id': 'p%d' % (i + 1), 'pos': list(p), 'fixed': True} for i, p in enumerate(points)]
    out = []
    for i, c in enumerate(curves):
        one = {'id': 'k%d' % (i + 1), 'construction': False, 'type': c[0]}
        if c[0] == 'line':
            one.update(a=c[1], b=c[2])
        elif c[0] == 'arc':
            one.update(c=c[1], a=c[2], b=c[3])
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


def design(name, features):
    return {'format': 'solidcraft/101', 'name': name, 'units': 'mm', 'params': [], 'features': features, 'components': [{'id': 2, 'name': name, 'parent': 0}],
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
    return out


if __name__ == '__main__':
    here = os.path.dirname(os.path.abspath(__file__))
    for name, d in designs().items():
        with open(os.path.join(here, name + '.json'), 'w') as f:
            json.dump(d, f, indent=1)
            f.write('\n')
