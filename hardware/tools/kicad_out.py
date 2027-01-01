# -*- coding: utf-8 -*-
"""Writes the routed board as a KiCad 9 PCB, with its project, rules and library tables.

The footprints are KiCad's own files, copied in whole with nets added to their pads. Tracks and vias are the stored
route. Zones carry only their outline: KiCad fills them itself. What was written is read back and compared.
"""
import json
import os
import uuid

import kit
import packages
import sexpr as S
from sexpr import Q

NAMESPACE = uuid.UUID('6b6e6f63-6b6f-6666-8000-0000000000c4')
OX, OY = 30.0, 30.0
LAYERS = [(0, 'F.Cu', 'signal', None), (2, 'B.Cu', 'signal', None), (9, 'F.Adhes', 'user', 'F.Adhesive'), (11, 'B.Adhes', 'user', 'B.Adhesive'), (13, 'F.Paste', 'user', None), (15, 'B.Paste', 'user', None),
          (5, 'F.SilkS', 'user', 'F.Silkscreen'), (7, 'B.SilkS', 'user', 'B.Silkscreen'), (1, 'F.Mask', 'user', None), (3, 'B.Mask', 'user', None),
          (17, 'Dwgs.User', 'user', 'User.Drawings'), (19, 'Cmts.User', 'user', 'User.Comments'), (25, 'Edge.Cuts', 'user', None), (27, 'Margin', 'user', None),
          (31, 'F.CrtYd', 'user', 'F.Courtyard'), (29, 'B.CrtYd', 'user', 'B.Courtyard'), (35, 'F.Fab', 'user', None), (33, 'B.Fab', 'user', None)]


def uid(*parts):
    return Q(str(uuid.uuid5(NAMESPACE, '|'.join(str(p) for p in parts))))


def n(v):
    return float(round(v, 4))


class Frame(object):
    def __init__(self, board):
        self.h = board.height

    def __call__(self, x, y):
        return [n(OX + x), n(OY + self.h - y)]


def effects(size, width=None, justify=None, hide=False):
    font = ['font', ['size', n(size), n(size)], ['thickness', n(width or max(0.1, size * 0.15))]]
    out = ['effects', font]
    if justify:
        out.append(['justify'] + justify)
    return out


def turn(node, rot):
    """Adds the footprint's own rotation to the angle of a pad or a text."""
    at = S.kid(node, 'at')
    if at is not None and rot:
        angle = (float(at[3]) if len(at) > 3 else 0.0) + rot
        at[:] = at[:3] + ([n(angle % 360)] if angle % 360 else [])


def footprint_node(board, xy, name, ref, value, x, y, rot, key, part=None, nets=None, big=False, path=None, extra=None):
    extra = {} if extra is None else extra
    """One footprint: the library file with its own place, reference, value, nets and identifiers."""
    source = S.parse(S.dump(packages.footprint(name)))[0]
    out = ['footprint', Q('coldread:' + name), ['layer', Q('F.Cu')], ['uuid', uid(board.name, key)], ['at'] + xy(x, y) + ([n(rot)] if rot else [])]
    pin_names = dict((q.number, q.name) for q in part.symbol.pins) if part is not None else {}
    bare = 0
    for k, node in enumerate(source[2:]):
        if not isinstance(node, list) or node[0] in ('group', 'version', 'generator', 'generator_version', 'layer', 'uuid', 'tedit'):
            continue
        for i, x_ in enumerate(node):
            if isinstance(x_, list) and x_[0] in ('uuid', 'tstamp'):
                node[i] = ['uuid', uid(board.name, key, k)]
        if node[0] == 'property':
            if node[1] == 'Reference':
                node[2] = Q(ref)
                layer = S.kid(node, 'layer')
                box = packages.fab(name)
                if part is not None and big and box:        # printed under the part, where it meets nothing
                    node[:] = ['property', Q('Reference'), Q(ref), ['at', n((box[0] + box[2]) / 2.0), n(-(box[1] + box[3]) / 2.0), 0], ['layer', Q('F.SilkS')], ['uuid', uid(board.name, key, k)],
                               effects(0.8, 0.14)]
                elif layer is not None:
                    layer[1] = Q('F.Fab')
            elif node[1] == 'Value':
                node[2] = Q(value)
            turn(node, rot)
        elif node[0] == 'fp_text':
            turn(node, rot)
        elif node[0] == 'pad':
            turn(node, rot)
            if node[2] == 'np_thru_hole':
                bare += 1
            net = part.nets.get(str(node[1])) if part is not None and node[1] != '' else None
            if part is not None and net == kit.NC and str(node[1]) in pin_names:      # the name KiCad gives a pin left open on purpose
                label = pin_names[str(node[1])].replace('/', '{slash}')
                net = 'unconnected-(%s%s-Pad%s)' % (ref, '-' + label if label not in ('~', '', node[1]) else '', node[1])
                nets.setdefault(net, len(nets) + 1)
                extra[net] = nets[net]
            if net and net != kit.NC and any(l.endswith('Cu') for l in S.kid(node, 'layers')[1:]):
                spot = [i for i, x_ in enumerate(node) if isinstance(x_, list) and x_[0] == 'uuid']
                node.insert(spot[0] if spot else len(node), ['net', nets[net], Q(net if net in extra else '/' + net)])
        elif node[0] == 'zone':                 # a zone inside a footprint is stored in board coordinates
            import math
            c, s_ = math.cos(math.radians(rot)), math.sin(math.radians(rot))
            ox, oy = xy(x, y)
            for q in S.kids(S.kid(S.kid(node, 'polygon'), 'pts'), 'xy'):
                a, b = float(q[1]), float(q[2])
                q[1], q[2] = n(ox + a * c + b * s_), n(oy - a * s_ + b * c)
        elif node[0] == 'attr' and part is not None and part.key == 'TP':
            node[:] = ['attr', 'exclude_from_pos_files', 'exclude_from_bom']
        elif node[0] == 'attr' and part is None:
            node[:] = ['attr', 'board_only'] + [a for a in node[1:] if a not in ('board_only',)]
        out.append(node)
    if path:
        out.append(['path', Q(path)])
    return out


def write_pcb(board, route, path):
    d = board.design
    xy = Frame(board)
    names = sorted(set(pad.net for pad in board.pads() if pad.net))
    nets = dict((name, i + 1) for i, name in enumerate(names))
    inner = ['In%d.Cu' % (i + 1) for i in range(len(board.plane_layers))]
    sheets = ['F.Cu', 'B.Cu'] + [name for name, what in zip(inner, board.plane_layers) if what == 'SIG']
    stack = [LAYERS[0]] + [(4 + 2 * i, name, 'signal' if board.plane_layers[i] == 'SIG' else 'power', None) for i, name in enumerate(inner)] + LAYERS[1:]
    top = ['kicad_pcb', ['version', '20241229'], ['generator', Q('coldread_tools')], ['generator_version', Q('9.0')],
           ['general', ['thickness', 1.6], ['legacy_teardrops', 'no']], ['paper', Q('A3')],
           ['title_block', ['title', Q(d.title)], ['date', Q(d.date)], ['rev', Q(d.revision)], ['company', Q(d.company)], ['comment', '1', Q(d.comment)]],
           ['layers'] + [[str(i), Q(name), kind] + ([Q(user)] if user else []) for i, name, kind, user in stack],
           ['setup', ['pad_to_mask_clearance', 0], ['allow_soldermask_bridges_in_footprints', 'no']], ['net', 0, Q('')]]
    top += [['net', nets[x], Q('/' + x)] for x in names]
    extra, at_ = {}, len(top)
    root = kit.uid(d.key, 'root')
    for p in board.placed:
        name = p.part.footprint.split(':')[1]
        top.append(footprint_node(board, xy, name, p.ref, p.part.value, p.cx, p.cy, p.rot, ('fp', p.ref), p.part, nets, is_big(p),
                                  '/' + kit.uid(d.key, 'symbol', p.ref), extra))
    for i, (x, y, _r) in enumerate(board.holes):
        top.append(footprint_node(board, xy, 'MountingHole_3.2mm_M3', 'H%d' % (i + 1), 'M3', x, y, 0, ('hole', i)))
    for i, (x, y) in enumerate(board.fiducials):
        top.append(footprint_node(board, xy, 'Fiducial_1mm_Mask2mm', 'FID%d' % (i + 1), 'Fiducial', x, y, 0, ('fid', i)))
    del root
    top[at_:at_] = [['net', k, Q(x)] for x, k in sorted(extra.items(), key=lambda t: t[1])]
    outline = board.outline
    for i, a in enumerate(outline):
        b = outline[(i + 1) % len(outline)]
        top.append(['gr_line', ['start'] + xy(*a), ['end'] + xy(*b), ['stroke', ['width', 0.05], ['type', 'default']], ['layer', Q('Edge.Cuts')], ['uuid', uid(board.name, 'edge', i)]])
    for i, (x, y, value, size, rot, _weight, anchor, _spacing) in enumerate(board.silk_texts):
        just = {'start': ['left'], 'end': ['right'], 'middle': None}[anchor]
        top.append(['gr_text', Q(value), ['at'] + xy(x, y) + [n(rot)], ['layer', Q('F.SilkS')], ['uuid', uid(board.name, 'silk', i)], effects(size * 0.86, max(0.12, size * 0.16), just)])
    for i, (x, y, value, size, _rot, _weight, _anchor, _spacing) in enumerate(board.silk_back):
        top.append(['gr_text', Q(value), ['at'] + xy(board.width - x, y) + [0.0], ['layer', Q('B.SilkS')], ['uuid', uid(board.name, 'back', i)], effects(size * 0.86, max(0.12, size * 0.16), ['mirror'])])
    for i, (pts, width) in enumerate(board.silk_lines):
        for k, (a, b) in enumerate(zip(pts, pts[1:])):
            top.append(['gr_line', ['start'] + xy(*a), ['end'] + xy(*b), ['stroke', ['width', n(width)], ['type', 'solid']], ['layer', Q('F.SilkS')], ['uuid', uid(board.name, 'legend', i, k)]])
    for i, (layer, pts, width, net) in enumerate(route.tracks):
        for k, (a, b) in enumerate(zip(pts, pts[1:])):
            top.append(['segment', ['start'] + xy(*a), ['end'] + xy(*b), ['width', n(width)], ['layer', Q(sheets[layer])], ['net', nets[net]], ['uuid', uid(board.name, 'seg', i, k)]])
    for i, (x, y, net) in enumerate(route.vias):
        top.append(['via', ['at'] + xy(x, y), ['size', 0.6], ['drill', 0.3], ['layers', Q('F.Cu'), Q('B.Cu')], ['net', nets[net]], ['uuid', uid(board.name, 'via', i)]])
    w, h = board.width, board.height
    rect = ['polygon', ['pts'] + [['xy'] + xy(*q) for q in ((0.3, 0.3), (w - 0.3, 0.3), (w - 0.3, h - 0.3), (0.3, h - 0.3))]]
    for index, (net, layer) in enumerate([('GND', 'F.Cu'), ('GND', 'B.Cu')] + [x for x in zip(board.plane_layers, inner) if x[0] != 'SIG']):
        solid = ['connect_pads', ['clearance', 0.3]] if layer.startswith('In') else ['connect_pads', 'yes', ['clearance', 0.4]]
        top.append(['zone', ['net', nets[net]], ['net_name', Q('/' + net)], ['layer', Q(layer)], ['uuid', uid(board.name, 'zone', index)], ['name', Q('%s %s' % (net, layer))],
                    ['hatch', 'edge', 0.5], solid, ['min_thickness', 0.2], ['filled_areas_thickness', 'no'],
                    ['fill', 'yes', ['thermal_gap', 0.3], ['thermal_bridge_width', 0.3], ['island_removal_mode', 0]], rect])
    for i, (x0, y0, x1, y1) in enumerate(board.keepouts_top):
        top.append(['zone', ['net', 0], ['net_name', Q('')], ['layer', Q('F.Cu')], ['uuid', uid(board.name, 'keepout', i)], ['name', Q('no top copper under the module')], ['hatch', 'edge', 0.5],
                    ['connect_pads', ['clearance', 0]], ['min_thickness', 0.25], ['filled_areas_thickness', 'no'],
                    ['keepout', ['tracks', 'not_allowed'], ['vias', 'allowed'], ['pads', 'allowed'], ['copperpour', 'not_allowed'], ['footprints', 'allowed']],
                    ['fill', ['thermal_gap', 0.5], ['thermal_bridge_width', 0.5]], ['polygon', ['pts'] + [['xy'] + xy(*q) for q in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]]])
    text = S.dump(top) + '\n'
    with open(path, 'w', encoding='utf-8', newline='\n') as fh:
        fh.write(text)
    return text


def is_big(p):
    """Parts large enough to carry their reference on the silkscreen. The rest have it on the assembly layer."""
    if not p.outline or not p.part.footprint.split(':')[1].startswith(('TSSOP', 'SOIC', 'L_', 'CP_')):
        return False
    x0, y0, x1, y1 = p.outline
    return (x1 - x0) * (y1 - y0) > 20


def read_back(text, board, route):
    problems = []
    top = S.parse(text)[0]
    by_ref = {}
    for fp in S.kids(top, 'footprint'):
        for p in S.kids(fp, 'property'):
            if p[1] == 'Reference':
                by_ref[str(p[2])] = fp
    for p in board.placed:
        fp = by_ref.get(p.ref)
        if fp is None:
            problems.append('%s is missing from the board file' % p.ref)
            continue
        for pad in S.kids(fp, 'pad'):
            if pad[1] == '' or not any(x.endswith('Cu') for x in S.kid(pad, 'layers')[1:]):
                continue
            net = S.kid(pad, 'net')
            want = p.part.nets.get(str(pad[1]))
            want = None if want in (None, kit.NC) else '/' + want
            have = str(net[2]) if net and not str(net[2]).startswith('unconnected-') else None
            if have != want:
                problems.append('%s pad %s is on %s in the file, %s in the design' % (p.ref, pad[1], net, want))
    for what, have, want in (('segments', len(S.kids(top, 'segment')), sum(len(t[1]) - 1 for t in route.tracks)), ('vias', len(S.kids(top, 'via')), len(route.vias))):
        if have != want:
            problems.append('%s: %d in the file, %d in the route' % (what, have, want))
    return problems


def write_project(board, folder, name):
    base = {'clearance': 0.2, 'track_width': 0.2, 'via_diameter': 0.6, 'via_drill': 0.3, 'bus_width': 12, 'diff_pair_gap': 0.25, 'diff_pair_via_gap': 0.25, 'diff_pair_width': 0.2,
            'line_style': 0, 'microvia_diameter': 0.3, 'microvia_drill': 0.1, 'pcb_color': 'rgba(0, 0, 0, 0.000)', 'schematic_color': 'rgba(0, 0, 0, 0.000)', 'wire_width': 6}
    classes = [dict(base, name='Default', priority=2147483647), dict(base, name='HV', priority=0)]
    project = {
        'board': {'design_settings': {'defaults': {}, 'rules': {
            'min_clearance': 0.15, 'min_copper_edge_clearance': 0.3, 'min_hole_clearance': 0.25, 'min_hole_to_hole': 0.25, 'min_through_hole_diameter': 0.3,
            'min_track_width': 0.2, 'min_via_annular_width': 0.13, 'min_via_diameter': 0.6, 'min_text_height': 0.5, 'min_text_thickness': 0.08, 'min_silk_clearance': 0.0}}},
        'meta': {'filename': name + '.kicad_pro', 'version': 3},
        'net_settings': {'classes': classes, 'meta': {'version': 4}, 'netclass_patterns': [{'netclass': 'HV', 'pattern': '/' + x} for x in sorted(board.hv)]},
    }
    with open(os.path.join(folder, name + '.kicad_pro'), 'w', encoding='utf-8', newline='\n') as fh:
        json.dump(project, fh, indent=2, sort_keys=True)
        fh.write('\n')
    rules = ['(version 1)', '', '# Nets that see ignition flyback, about 400 V: 1.0 mm to everything else.',
             '# Two pads of one part are left to its package, and checked at 0.2 mm like the rest.',
             '(rule "high voltage"', '  (constraint clearance (min 1.0mm))',
             "  (condition \"A.NetClass == 'HV' && !(A.Type == 'Pad' && B.Type == 'Pad' && A.Parent == B.Parent)\"))", '']
    with open(os.path.join(folder, name + '.kicad_dru'), 'w', encoding='utf-8', newline='\n') as fh:
        fh.write('\n'.join(rules))
    with open(os.path.join(folder, 'fp-lib-table'), 'w', encoding='utf-8', newline='\n') as fh:
        fh.write('(fp_lib_table\n  (version 7)\n  (lib (name "coldread")(type "KiCad")(uri "${KIPRJMOD}/../coldread.pretty")(options "")(descr "Footprints used, copied from the KiCad library"))\n)\n')
    with open(os.path.join(folder, 'sym-lib-table'), 'w', encoding='utf-8', newline='\n') as fh:
        fh.write('(sym_lib_table\n  (version 7)\n  (lib (name "coldread")(type "KiCad")(uri "${KIPRJMOD}/coldread.kicad_sym")(options "")(descr "Symbols drawn by hardware/tools"))\n)\n')


def placement_csv(board, path):
    """Pick-and-place file: the centre of every fitted surface-mount part."""
    rows = ['Designator,Value,Footprint,Mid X (mm),Mid Y (mm),Rotation (deg),Layer']
    for p in sorted(board.placed, key=lambda p: (p.ref.rstrip('0123456789'), int(''.join(c for c in p.ref if c.isdigit()) or 0))):
        if p.ref.startswith('TP') or any(pad.th for pad in p.pkg.pads):
            continue
        rows.append('%s,%s,%s,%.3f,%.3f,%d,Top' % (p.ref, p.part.value.replace(',', ' '), p.part.footprint.split(':')[1], p.cx, p.cy, p.rot))
    with open(path, 'w', encoding='utf-8', newline='\n') as fh:
        fh.write('\n'.join(rows) + '\n')
    return len(rows) - 1
