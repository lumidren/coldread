# -*- coding: utf-8 -*-
"""Path-traced renders of the two boards.

    python3 hardware/tools/render3d.py                 every figure, final quality
    python3 hardware/tools/render3d.py --draft         quick look, half size, few samples
    python3 hardware/tools/render3d.py coldread-hero   only the figures whose name contains that

What is drawn is the layout itself: the placed parts, the pads, the copper of the stored route and the legend of the
footprints. This file turns that into a scene (triangles with a material each, the board surface as a texture, the
printing on the parts as another) and hands it to raytrace.mjs and raytrace.rs.

Needs Node, rustc and Chrome or Chromium. These are renders, not photographs, and every picture says so.
"""
import array
import json
import math
import os
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import packages  # noqa: E402
import pcb_model as M  # noqa: E402
import pcb_route as R  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(ROOT, 'docs', 'img')
CHROME = [c for c in (os.environ.get('CHROME', ''), 'C:/Program Files/Google/Chrome/Application/chrome.exe', '/opt/pw-browsers/chromium', '/usr/bin/chromium', '/usr/bin/google-chrome') if c and os.path.exists(c)][0]
WORK = os.environ.get('COLDREAD_BUILD_DIR') or os.path.join(tempfile.gettempdir(), 'coldread-render')
SCALE = 28                      # texture pixels per millimetre; close-ups use more
LIFT = 0.15                     # between the sheets of the exploded view, as a part of the board's width
FR4 = '#8c8358'
MONO = "'JetBrains Mono', Consolas, 'SFMono-Regular', Menlo, 'DejaVu Sans Mono', monospace"
SANS = "Inter, 'Segoe UI', 'Helvetica Neue', Arial, sans-serif"
FAMILIES = {'mono': MONO, 'sans': SANS}
NOTE = 'Path-traced from the routed layout files. Not a photograph.'


def lin(c):
    c /= 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def linear(color):
    return [lin(v) for v in M.rgb(color)]


def esc(value):
    return value.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


# --------------------------------------------------------------------------
# Geometry: solids to triangles
# --------------------------------------------------------------------------
def newell(points):
    n = [0.0, 0.0, 0.0]
    for i, p in enumerate(points):
        q = points[(i + 1) % len(points)]
        n[0] += (p[1] - q[1]) * (p[2] + q[2])
        n[1] += (p[2] - q[2]) * (p[0] + q[0])
        n[2] += (p[0] - q[0]) * (p[1] + q[1])
    length = math.sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]) or 1.0
    return (n[0] / length, n[1] / length, n[2] / length)


def roughness(color, mat):
    r, g, b = M.rgb(color)
    if mat == 'metal':
        if r - b > 60:
            return 0.2          # gold
        if color in (M.TIN, '#bfc5cc'):
            return 0.36         # tinned leads and solder
        return 0.36             # stamped shields and cans: satin, not mirror
    if mat == 'fr4':
        return 0.65
    lum = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    if lum < 0.03:
        return 0.42             # moulding compound and black nylon: a soft sheen
    if lum > 0.6:
        return 0.36
    return 0.48


def add_obj(out, o, offset, board_index, decal=True):
    """Triangles of one solid. Faces that meet at less than 40 degrees share their
    normals, so cylinders and rounded shells shade smooth while boxes stay crisp."""
    ox, oy, oz = offset
    if not o.faces:
        return
    centre = tuple((o.lo[i] + o.hi[i]) / 2.0 for i in range(3))
    normals, at = [], {}
    for index, (points, color, mat, edge) in enumerate(o.faces):
        n = newell(points)
        mid = [sum(p[i] for p in points) / len(points) for i in range(3)]
        if n[0] * (mid[0] - centre[0]) + n[1] * (mid[1] - centre[1]) + n[2] * (mid[2] - centre[2]) < 0:
            n = (-n[0], -n[1], -n[2])
        normals.append(n)
        for p in points:
            at.setdefault((round(p[0], 3), round(p[1], 3), round(p[2], 3)), []).append(index)
    for index, (points, color, mat, edge) in enumerate(o.faces):
        n = normals[index]
        vn = []
        for p in points:
            sx = sy = sz = 0.0
            for other in at[(round(p[0], 3), round(p[1], 3), round(p[2], 3))]:
                m = normals[other]
                if m[0] * n[0] + m[1] * n[1] + m[2] * n[2] > 0.766:
                    sx += m[0]; sy += m[1]; sz += m[2]
            length = math.sqrt(sx * sx + sy * sy + sz * sz) or 1.0
            vn.append((sx / length, sy / length, sz / length))
        kind = 1.0 if mat == 'metal' else 3.0 if mat == 'emit' else 0.0
        rough = roughness(color, mat)
        layer = 0.0
        if decal and n[2] > 0.99 and kind != 3.0:
            layer = 1.0 if points[0][2] < 10.9 else 2.0
        rgb = linear(color)
        if kind == 1.0:                 # a metal reflects less than its paint colour suggests
            rgb = [c * (0.9 if rough < 0.25 else 0.62) for c in rgb]
        for k in range(1, len(points) - 1):
            for j in (0, k, k + 1):
                out.extend((points[j][0] + ox, points[j][1] + oy, points[j][2] + oz))
            for j in (0, k, k + 1):
                out.extend(vn[j])
            out.extend(rgb)
            out.extend((kind, rough, layer, float(board_index)))


def add_board(out, board, offset, board_index):
    if getattr(board, 'bare', False):           # parts only, floating
        return
    thick = getattr(board, 'thick', 1.6)
    slab = M.Obj()
    top = [(x, y, 0.0) for x, y in board.outline]
    slab.face(top, '#0b0b0c', 'mask', False)
    start = len(out)
    add_obj(out, slab, offset, board_index)
    for i in range(start, len(out), 25):
        out[i + 21], out[i + 23] = 2.0, 0.0                    # the textured top
    under = M.Obj()
    under.face([(x, y, -thick) for x, y in board.outline], '#0b0b0c', 'mask', False)
    start = len(out)
    add_obj(out, under, offset, board_index)
    for i in range(start, len(out), 25):
        out[i + 21], out[i + 23] = 5.0, 0.0
    edge = M.Obj()
    n = len(board.outline)
    for i in range(n):
        p, q = board.outline[i], board.outline[(i + 1) % n]
        edge.face([(p[0], p[1], -thick), (q[0], q[1], -thick), (q[0], q[1], 0.0), (p[0], p[1], 0.0)], FR4, 'fr4', False)
    add_obj(out, edge, offset, board_index)
    for hx, hy, r in board.holes:                              # plated barrels
        wall = M.Obj()
        ring = M.ring2d(hx, hy, r, 32)
        for i in range(32):
            p, q = ring[i], ring[(i + 1) % 32]
            wall.face([(p[0], p[1], -thick), (q[0], q[1], -thick), (q[0], q[1], 0.0), (p[0], p[1], 0.0)], FR4, 'fr4', False)
        add_obj(out, wall, offset, board_index)
    for slot in board.slots:
        wall = M.Obj()
        for i in range(len(slot)):
            p, q = slot[i], slot[(i + 1) % len(slot)]
            wall.face([(p[0], p[1], -thick), (q[0], q[1], -thick), (q[0], q[1], 0.0), (p[0], p[1], 0.0)], FR4, 'fr4', False)
        add_obj(out, wall, offset, board_index)


def all_objs(board):
    out = []
    for p in board.placed:
        out += p.objs
    return out + list(board.extra_objs)


# --------------------------------------------------------------------------
# Textures: the board surface and the printing on the parts, drawn by Chrome
# --------------------------------------------------------------------------


def board_map(board, route):
    """The top of a board. Red: bare gold. Green: copper under the mask. Blue: legend. Magenta: a drill. White: a hole through the board."""
    W, H = board.width, board.height
    f = lambda y: H - y  # noqa: E731
    o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %g %g" width="%d" height="%d">' % (W, H, W * SCALE, H * SCALE),
         '<rect width="%g" height="%g" fill="#000"/>' % (W, H)]
    o.append('<g fill="#0f0">%s</g>' % ''.join('<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f"/>' % (x0, f(y1), x1 - x0, y1 - y0)
                                                for net in sorted(route.pours) for x0, y0, x1, y1 in route.pours[net].get(0, [])))
    o.append('<g fill="none" stroke="#0f0" stroke-linecap="round" stroke-linejoin="round">%s</g>' % ''.join(
        '<polyline points="%s" stroke-width="%.2f"/>' % (' '.join('%.3f,%.3f' % (x, f(y)) for x, y in pts), width)
        for layer, pts, width, net in route.tracks if layer == 0))
    o.append('<g fill="#0f0">%s</g>' % ''.join('<circle cx="%.3f" cy="%.3f" r="0.33"/>' % (x, f(y)) for x, y, net in route.vias))
    o.append('<g fill="#000">%s</g>' % ''.join('<circle cx="%.3f" cy="%.3f" r="0.09"/>' % (x, f(y)) for x, y, net in route.vias))
    silk, solid = [], []
    for p in board.placed:
        for pts, width, filled in packages.silk(p.part.footprint.split(':')[1]):
            at = [M.rot_point(x, y, p.rot) for x, y in pts]
            (solid if filled else silk).append('<polyline points="%s" stroke-width="%.2f"/>' % (' '.join('%.3f,%.3f' % (p.cx + x, f(p.cy + y)) for x, y in at), width))
    o.append('<g fill="none" stroke="#00f" stroke-linecap="round">%s</g><g fill="#00f" stroke="#00f">%s</g>' % (''.join(silk), ''.join(solid)))
    for x, y, value, size, rot, weight, anchor, spacing in board.silk_texts:
        o.append('<text transform="translate(%.2f %.2f) rotate(%d)" font-family="%s" font-size="%.2f" font-weight="%d" fill="#00f" text-anchor="%s" '
                 'letter-spacing="%.2f" dominant-baseline="central">%s</text>' % (x, f(y), -rot, SANS if size > 3 else MONO, size, weight, anchor, spacing, esc(value)))
    o.append('<g stroke="#00f" fill="none" stroke-linecap="round" stroke-linejoin="round">%s</g>' % ''.join(
        '<polyline points="%s" stroke-width="%.2f"/>' % (' '.join('%.3f,%.3f' % (x, f(y)) for x, y in pts), width) for pts, width in board.silk_lines))
    for fx, fy in board.fiducials:
        o.append('<circle cx="%.2f" cy="%.2f" r="1.0" fill="#000"/><circle cx="%.2f" cy="%.2f" r="0.5" fill="#f00"/>' % (fx, f(fy), fx, f(fy)))
    pads, drills = [], []
    for pad in board.pads():
        pads.append('<polygon points="%s"/>' % ' '.join('%.3f,%.3f' % (x, f(y)) for x, y in pad.poly))
        if pad.th:
            drills.append(pad.hole_svg(pad.center[0], f(pad.center[1])))
    o.append('<g fill="#f00">%s</g><g fill="#f0f">%s</g>' % (''.join(pads), ''.join(drills)))
    for hx, hy, r in board.holes:
        o.append('<circle cx="%.2f" cy="%.2f" r="%.2f" fill="#000"/><circle cx="%.2f" cy="%.2f" r="%.2f" fill="none" stroke="#00f" stroke-width="0.15"/>'
                 '<circle cx="%.2f" cy="%.2f" r="%.2f" fill="#fff"/>' % (hx, f(hy), r + 1.9, hx, f(hy), r + 1.6, hx, f(hy), r))
    o.append('</svg>')
    return '\n'.join(o)


class Back(object):
    """The underside of a board, turned over: x is mirrored so that it can be lit and textured like a top."""

    def __init__(self, board, route):
        self.front, self.route = board, route
        self.name = board.name + '-back'
        self.width, self.height = board.width, board.height
        W = board.width
        self.outline = [(W - x, y) for x, y in reversed(board.outline)]
        self.holes = [(W - x, y, r) for x, y, r in board.holes]
        self.slots, self.placed, self.anchors = [], [], {}
        self.extra_objs = []
        for pad in board.pads():
            if not pad.th or pad.pin.startswith('NP'):
                continue
            x, y = W - pad.center[0], pad.center[1]
            xs = [p[0] for p in pad.poly]
            r = (max(xs) - min(xs)) / 2.0
            self.extra_objs.append(M.cone(x, y, r * 0.82, 0.42, 0.0, 0.85, '#c3c8cf', top='#d2d6dc', mat='metal', n=20))
            self.extra_objs.append(M.cylinder(x, y, min(0.36, (pad.drill or 0.8) / 2.0 - 0.08), 0.85, 1.5, M.TIN, top='#d9dde2', mat='metal', n=12))

    def map(self):
        b, route = self.front, self.route
        W, H = b.width, b.height
        f = lambda y: H - y  # noqa: E731
        m = lambda x: W - x  # noqa: E731
        o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %g %g" width="%d" height="%d">' % (W, H, W * SCALE, H * SCALE),
             '<rect width="%g" height="%g" fill="#000"/>' % (W, H)]
        o.append('<g fill="#0f0">%s</g>' % ''.join('<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f"/>' % (m(x1), f(y1), x1 - x0, y1 - y0)
                                                    for net in sorted(route.pours) for x0, y0, x1, y1 in route.pours[net].get(1, [])))
        o.append('<g fill="none" stroke="#0f0" stroke-linecap="round" stroke-linejoin="round">%s</g>' % ''.join(
            '<polyline points="%s" stroke-width="%.2f"/>' % (' '.join('%.3f,%.3f' % (m(x), f(y)) for x, y in pts), width)
            for layer, pts, width, net in route.tracks if layer == 1))
        o.append('<g fill="#0f0">%s</g>' % ''.join('<circle cx="%.3f" cy="%.3f" r="0.33"/>' % (m(x), f(y)) for x, y, net in route.vias))
        o.append('<g fill="#000">%s</g>' % ''.join('<circle cx="%.3f" cy="%.3f" r="0.09"/>' % (m(x), f(y)) for x, y, net in route.vias))
        for x, y, value, size, rot, weight, anchor, spacing in b.silk_back:
            style = ' font-style="italic"' if value == 'lumidren' else ''
            o.append('<text transform="translate(%.2f %.2f)" font-family="%s" font-size="%.2f" font-weight="%d" fill="#00f" text-anchor="%s" '
                     'letter-spacing="%.2f" dominant-baseline="central"%s>%s</text>' % (
                         x, f(y), "Georgia, 'Times New Roman', serif" if value == 'lumidren' else SANS, size, weight, anchor, spacing, style, esc(value)))
        for label, x, y in getattr(b, 'back_marks', ()):      # a box per wheel, to tick with a paint pen
            o.append('<rect x="%.2f" y="%.2f" width="7.6" height="5.0" rx="0.6" fill="none" stroke="#00f" stroke-width="0.3"/>' % (m(x) - 3.8, f(y) - 2.5))
            o.append('<text x="%.2f" y="%.2f" font-family="%s" font-size="1.7" font-weight="800" fill="#00f" text-anchor="middle">%s</text>' % (m(x), f(y) - 3.2, SANS, label))
        pads, drills = [], []
        for pad in b.pads():
            if pad.th:
                pads.append('<polygon points="%s"/>' % ' '.join('%.3f,%.3f' % (m(x), f(y)) for x, y in pad.poly))
                drills.append(pad.hole_svg(m(pad.center[0]), f(pad.center[1])))
        o.append('<g fill="#f00">%s</g><g fill="#f0f">%s</g>' % (''.join(pads), ''.join(drills)))
        for hx, hy, r in b.holes:
            o.append('<circle cx="%.2f" cy="%.2f" r="%.2f" fill="#000"/><circle cx="%.2f" cy="%.2f" r="%.2f" fill="#fff"/>' % (m(hx), f(hy), r + 1.9, m(hx), f(hy), r))
        o.append('</svg>')
        return '\n'.join(o)


class Sheet(object):
    """One copper layer of a board on its own thin sheet, for the exploded view."""

    def __init__(self, board, route, which):
        self.front, self.route, self.which = board, route, which
        self.name = '%s-sheet-%s' % (board.name, which)
        self.width, self.height, self.outline, self.holes, self.slots = board.width, board.height, board.outline, board.holes, []
        self.placed, self.extra_objs, self.anchors, self.thick = [], [], {}, 0.5

    def map(self):
        b, route = self.front, self.route
        W, H = b.width, b.height
        f = lambda y: H - y  # noqa: E731
        o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %g %g" width="%d" height="%d">' % (W, H, W * SCALE, H * SCALE), '<rect width="%g" height="%g" fill="#000"/>' % (W, H)]
        if self.which.startswith('tracks'):
            sheet = int(self.which.split(':')[1])
            o.append('<g fill="none" stroke="#f00" stroke-linecap="round" stroke-linejoin="round">%s</g>' % ''.join(
                '<polyline points="%s" stroke-width="%.2f"/>' % (' '.join('%.3f,%.3f' % (x, f(y)) for x, y in pts), width) for layer, pts, width, net in route.tracks if layer == sheet))
            o.append('<g fill="#f00">%s</g>' % ''.join('<circle cx="%.3f" cy="%.3f" r="0.3"/>' % (x, f(y)) for x, y, net in route.vias))
            o.append('<g fill="#f00">%s</g>' % ''.join('<polygon points="%s"/>' % ' '.join('%.3f,%.3f' % (x, f(y)) for x, y in p.poly) for p in b.pads() if p.th))
        else:
            net = self.which.split(':')[1]
            o.append('<rect x="0.5" y="0.5" width="%g" height="%g" rx="2" fill="#f00"/>' % (W - 1, H - 1))
            gaps = ['<circle cx="%.3f" cy="%.3f" r="0.55"/>' % (x, f(y)) for x, y, other in route.vias if other != net]
            for p in b.pads():
                if p.th and p.net != net:
                    xs = [q[0] for q in p.poly]
                    gaps.append('<circle cx="%.3f" cy="%.3f" r="%.3f"/>' % (p.center[0], f(p.center[1]), (max(xs) - min(xs)) / 2.0 + (1.0 if p.net in b.hv else 0.25)))
            o.append('<g fill="#000">%s</g>' % ''.join(gaps))
        for hx, hy, r in b.holes:
            o.append('<circle cx="%.2f" cy="%.2f" r="%.2f" fill="#000"/><circle cx="%.2f" cy="%.2f" r="%.2f" fill="#fff"/>' % (hx, f(hy), r + 0.5, hx, f(hy), r))
        o.append('</svg>')
        return '\n'.join(o)


class Parts(object):
    """Only the parts, lifted off their board."""

    def __init__(self, board):
        self.name, self.width, self.height, self.outline, self.holes, self.slots = board.name + '-parts', board.width, board.height, board.outline, [], []
        self.placed, self.extra_objs, self.anchors, self.bare = board.placed, board.extra_objs, {}, True

    def map(self):
        return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1" width="%d" height="%d"><rect width="1" height="1" fill="#000"/></svg>' % (self.width * SCALE, self.height * SCALE)


class Bare(object):
    """A board without its parts."""

    def __init__(self, board, route):
        self.front, self.route = board, route
        for k in ('width', 'height', 'outline', 'holes', 'slots'):
            setattr(self, k, getattr(board, k))
        self.name, self.placed, self.extra_objs, self.anchors, self.thick = board.name + '-bare', [], [], {}, 0.5

    def map(self):
        return board_map(self.front, self.route)


# --------------------------------------------------------------------------
# What the boards sit on: four brass standoffs each, on a dark studio floor
# --------------------------------------------------------------------------
STANDOFF = 8.4                       # an adapter stands on its pins at this height too
FLOOR = -1.6 - STANDOFF


def carrier(board):
    """Four M3 hex standoffs under one board, with the screw heads on top."""
    objs = []
    for hx, hy, r in board.holes:
        objs.append(M.cylinder(hx, hy, 2.75, FLOOR, -1.6, '#b9954a', mat='metal', n=6))
        objs.append(M.cone(hx, hy, 2.8, 2.5, 0.0, 1.9, '#2a2c30', top='#34363b', mat='metal', n=28))
        for a in (0.0, 90.0):
            dx, dy = math.cos(math.radians(a + 20)) * 1.5, math.sin(math.radians(a + 20)) * 1.5
            ex, ey = -math.sin(math.radians(a + 20)) * 0.28, math.cos(math.radians(a + 20)) * 0.28
            objs.append(M.prism([(hx - dx - ex, hy - dy - ey), (hx + dx - ex, hy + dy - ey), (hx + dx + ex, hy + dy + ey), (hx - dx + ex, hy - dy + ey)],
                                1.9, 1.93, '#0b0b0c'))
    return objs


def decal_map(board, high):
    """What is printed or etched on the tops of the parts, seen from straight above."""
    W, H = board.width, board.height
    f = lambda y: H - y  # noqa: E731
    o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %g %g" width="%d" height="%d">' % (W, H, W * SCALE, H * SCALE)]
    for obj in sorted(all_objs(board), key=lambda q: q.hi[2] if q.hi else 0):
        for points, color, opacity in obj.decals:
            zs = [p[2] for p in points]
            if max(zs) - min(zs) > 0.01 or (min(zs) >= 10.9) != high:
                continue
            o.append('<polygon points="%s" fill="%s" opacity="%.2f"/>' % (' '.join('%.3f,%.3f' % (p[0], f(p[1])) for p in points), color, opacity))
        for points, color, width, opacity in obj.lines:
            zs = [p[2] for p in points]
            if max(zs) - min(zs) > 0.01 or (min(zs) >= 10.9) != high:
                continue
            o.append('<polyline points="%s" fill="none" stroke="%s" stroke-width="%.3f" stroke-linecap="round" stroke-linejoin="round" opacity="%.2f"/>' % (
                ' '.join('%.3f,%.3f' % (p[0], f(p[1])) for p in points), color, width, opacity))
        for t in obj.texts:
            x, y, z = t['pos']
            if (z >= 10.9) != high:
                continue
            o.append('<text transform="translate(%.3f %.3f) rotate(%.1f)" font-family="%s" font-size="%.3f" font-weight="%d" fill="%s" text-anchor="%s" '
                     'dominant-baseline="central" letter-spacing="%.2f" opacity="%.2f">%s</text>' % (
                         x, f(y), -t['rot'], FAMILIES[t['family']], t['size'], t['weight'], t['color'], t['anchor'], t['spacing'], t['opacity'], esc(t['value'])))
    o.append('</svg>')
    return '\n'.join(o)


def chrome_png(svg_text, name, width, height, transparent=False):
    svg = os.path.join(WORK, name + '.svg')
    png = os.path.join(WORK, name + '.png')
    with open(svg, 'w', encoding='utf-8', newline='\n') as handle:
        handle.write(svg_text)
    args = [CHROME, '--headless=new', '--no-sandbox', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1',
            '--user-data-dir=' + os.path.join(WORK, 'chrome'), '--window-size=%d,%d' % (width, height), '--screenshot=' + png]
    if transparent:
        args.append('--default-background-color=00000000')
    subprocess.run(args + ['file:///' + svg.replace('\\', '/')], check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=240)
    return os.path.basename(png)


# --------------------------------------------------------------------------
# Scenes
# --------------------------------------------------------------------------
def orbit(target, azimuth, elevation, distance):
    az, el = math.radians(azimuth), math.radians(elevation)
    return [target[0] + distance * math.cos(el) * math.cos(az), target[1] + distance * math.cos(el) * math.sin(az), target[2] + distance * math.sin(el)]


def project(cam, width, height, p):
    """The pixel a point lands on: the same camera as raytrace.mjs."""
    def norm(v):
        length = math.sqrt(sum(c * c for c in v)) or 1.0
        return [c / length for c in v]

    def cross(a, b):
        return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    fwd = norm([cam['target'][i] - cam['pos'][i] for i in range(3)])
    right = norm(cross(fwd, [0, 0, 1]))
    up = cross(right, fwd)
    v = [p[i] - cam['pos'][i] for i in range(3)]
    depth = sum(v[i] * fwd[i] for i in range(3))
    tan_h = math.tan(math.radians(cam['fov']) / 2.0)
    sx = sum(v[i] * right[i] for i in range(3)) / depth / (tan_h * width / float(height))
    sy = sum(v[i] * up[i] for i in range(3)) / depth / tan_h
    return ((sx + 1) / 2.0 * width, (1 - sy) / 2.0 * height)


def trace(scene_path, name):
    png = os.path.join(WORK, name + '.png')
    subprocess.run(['node', os.path.join(HERE, 'raytrace.mjs'), scene_path, png], check=True)
    return png




LIGHTS = [
    {'dir': [-0.46, -0.22, 0.86], 'half': [34, 24], 'rad': [15.0, 14.6, 14.0]},  # key: a large soft box, above and to the left
    {'dir': [0.66, -0.52, 0.54], 'half': [26, 18], 'rad': [2.0, 2.2, 2.6]},      # a weak, cool fill from the camera side
    {'dir': [0.12, 0.86, 0.48], 'half': [56, 7], 'rad': [9.0, 7.9, 6.6]},      # a warm strip behind: the rim on mask and metal
]
MASK = {'base': None, 'copper': None, 'silk': [0.87, 0.87, 0.85], 'gold': [1.0, 0.77, 0.34],
        'rough': 0.6, 'coat': 0.011, 'goldRough': 0.3, 'bump': 0.5}
STUDIO = {'ambient': {'top': [0.11, 0.115, 0.13], 'horizon': [0.03, 0.031, 0.036]},
          'floor': {'albedo': [0.018, 0.018, 0.021], 'rough': 0.6, 'coat': 0.010, 'fade': [70.0, 350.0], 'sky': [0.0035, 0.0036, 0.0042]}}


class Entry(object):
    """One board in a scene: a front on its carrier, or a back lying on the table."""

    def __init__(self, board, route, offset, back=False, carrier_=True, view=None):
        self.board, self.route, self.offset, self.back, self.carrier = board, route, offset, back or view is not None, carrier_ and not back and view is None
        self.view = view or (Back(board, route) if back else board)


def make_scene(name, entries, camera, width, height, spp, floor_z, extra=(), exposure=0.42):
    tris = array.array('f')
    boards, textures, glows = [], [], []
    for index, e in enumerate(entries):
        view = e.view
        key = '%s-%d' % (view.name, SCALE)
        w, h = int(view.width * SCALE), int(view.height * SCALE)
        maps = []
        sources = (('map', view.map() if e.back else board_map(e.board, e.route), False),
                   ('low', decal_map(view, False), True), ('high', decal_map(view, True), True))
        for label, svg, transparent in sources:
            png = '%s-%s.png' % (key, label)
            if key not in make_scene.done:
                chrome_png(svg, '%s-%s' % (key, label), w, h, transparent)
            if png not in textures:
                textures.append(png)
            maps.append(textures.index(png))
        make_scene.done.add(key)
        boards.append({'ox': e.offset[0], 'oy': e.offset[1], 'w': view.width, 'h': view.height, 'scale': SCALE,
                       'map': maps[0], 'decalLow': maps[1], 'decalHigh': maps[2]})
        add_board(tris, view, e.offset, index)
        for o in all_objs(view):
            add_obj(tris, o, e.offset, index)
            for p, color, radius in o.glows:
                glows.append({'pos': [p[0] + e.offset[0], p[1] + e.offset[1], p[2] + e.offset[2]], 'color': linear(color), 'power': 1.3, 'reach': 6.0})
        if e.carrier:
            for o in carrier(e.board):
                add_obj(tris, o, e.offset, index, decal=False)
    for o in extra:
        add_obj(tris, o, (0.0, 0.0, 0.0), 0, decal=False)
    with open(os.path.join(WORK, name + '.tris'), 'wb') as handle:
        tris.tofile(handle)
    mask = dict(MASK, base=linear('#0d0d0e'), copper=linear('#1c1d20'))
    scene = {
        'triangles': name + '.tris', 'textures': textures, 'boards': boards, 'glows': glows,
        'width': width, 'height': height, 'spp': spp, 'exposure': exposure, 'camera': camera, 'lights': LIGHTS, 'emit': 1.5, 'clamp': float(os.environ.get('COLDREAD_CLAMP', 2.0)),
        'threads': int(os.environ.get('COLDREAD_THREADS', 4)),
        'ambient': STUDIO['ambient'],
        'floor': dict(STUDIO['floor'], z=floor_z, center=[camera['target'][0], camera['target'][1]]),
        'mask': mask,
    }
    path = os.path.join(WORK, name + '.json')
    with open(path, 'w', encoding='utf-8') as handle:
        json.dump(scene, handle)
    return path


make_scene.done = set()


# --------------------------------------------------------------------------
# Labels and the final picture
# --------------------------------------------------------------------------
PAGE = '''<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;background:#fff}
.f{position:relative;width:%(w)dpx;height:%(h)dpx;overflow:hidden;font-family:%(sans)s}
.f img{position:absolute;left:0;top:0;width:%(w)dpx;height:%(h)dpx;display:block}
.f svg{position:absolute;left:0;top:0}
.v{position:absolute;inset:0;background:radial-gradient(ellipse at 50%% 46%%,rgba(0,0,0,0) 52%%,rgba(0,0,0,.42) 100%%),linear-gradient(rgba(0,0,0,0) 86%%,rgba(0,0,0,.62) 100%%)}
.n{position:absolute;right:%(pad)dpx;bottom:%(foot)dpx;font-size:%(note)dpx;color:#8d897f;letter-spacing:.02em}
.t{position:absolute;left:%(pad)dpx;bottom:%(foot)dpx;font-size:%(note)dpx;color:#b9b4a6;font-weight:700;letter-spacing:.14em}
</style></head><body><div class="f"><img src="%(img)s"><div class="v"></div>%(overlay)s
<div class="t">%(tag)s</div><div class="n">%(notice)s</div></div></body></html>'''


def compose(name, png, width, height, tag='', callouts=(), quality=88):
    """callouts: (x, y, heading, text) in pixels. They are numbered on the picture and listed in a panel on the right."""
    unit = width / 1920.0
    overlay = ''
    if callouts:
        parts = []
        px, pw = width - 590 * unit, 560 * unit
        row = min(74 * unit, (height - 150 * unit) / len(callouts))
        ph = row * len(callouts) + 40 * unit
        py = (height - ph) / 2.0
        parts.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="%.1f" fill="#0c0c0d" opacity="0.93"/>' % (px, py, pw, ph, 14 * unit))
        parts.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" fill="#d6ae45"/>' % (px, py, 5 * unit, ph))
        for i, (sx, sy, head, sub) in enumerate(callouts):
            ly = py + 20 * unit + row * (i + 0.5)
            parts.append('<circle cx="%.1f" cy="%.1f" r="%.1f" fill="#0c0c0d" stroke="#d6ae45" stroke-width="%.1f"/>' % (sx, sy, 17 * unit, 3 * unit))
            parts.append('<text x="%.1f" y="%.1f" font-size="%.1f" font-weight="800" fill="#f4f1e8" text-anchor="middle">%d</text>' % (sx, sy + 6.5 * unit, 19 * unit, i + 1))
            parts.append('<circle cx="%.1f" cy="%.1f" r="%.1f" fill="#d6ae45"/>' % (px + 44 * unit, ly, 17 * unit))
            parts.append('<text x="%.1f" y="%.1f" font-size="%.1f" font-weight="800" fill="#0c0c0d" text-anchor="middle">%d</text>' % (px + 44 * unit, ly + 6.5 * unit, 19 * unit, i + 1))
            parts.append('<text x="%.1f" y="%.1f" font-size="%.1f" font-weight="700" fill="#f4f1e8">%s</text>' % (px + 76 * unit, ly - 4 * unit, 20 * unit, esc(head)))
            parts.append('<text x="%.1f" y="%.1f" font-size="%.1f" fill="#b9b4a6">%s</text>' % (px + 76 * unit, ly + 18 * unit, 14.5 * unit, esc(sub)))
        overlay = '<svg width="%d" height="%d" font-family="%s">%s</svg>' % (width, height, SANS, ''.join(parts))
    html = PAGE % dict(w=width, h=height, sans=SANS, img='file:///' + png.replace('\\', '/'), overlay=overlay, pad=int(30 * unit),
                       foot=int(22 * unit), note=int(15 * unit), tag=esc(tag), notice=esc(NOTE))
    page = os.path.join(WORK, name + '.html')
    with open(page, 'w', encoding='utf-8') as handle:
        handle.write(html)
    out = os.path.join(OUT, name + '.jpg')
    subprocess.run(['node', os.path.join(HERE, 'shot.mjs'), CHROME, 'file:///' + page.replace('\\', '/'), out, str(width), str(height), str(quality),
                    os.path.join(WORK, 'chrome-shot')], check=True)
    print('%-28s %5.0f kB' % (os.path.basename(out), os.path.getsize(out) / 1024.0), flush=True)
    return out


def anchors(board, names, camera, width, height, offset):
    out = []
    for ref, head, sub in names:
        if ref not in board.anchors:
            continue
        ax, ay, az = board.anchors[ref]
        for p in board.placed:              # a connector's marker sits on its body, not on the overhanging barrel
            if p.ref == ref and p.part.footprint.endswith('_RA'):
                ax, ay = p.cx, p.cy
        sx, sy = project(camera, width, height, (ax + offset[0], ay + offset[1], min(az, 16.0) + offset[2]))
        out.append((sx, sy, head, sub))
    return out


# --------------------------------------------------------------------------
# The figures
# --------------------------------------------------------------------------
def main():
    global SCALE
    import layouts
    os.makedirs(WORK, exist_ok=True)
    os.makedirs(OUT, exist_ok=True)
    draft = '--draft' in sys.argv
    only = [a for a in sys.argv[1:] if not a.startswith('--')]
    built = {}

    def get(name):
        if name not in built:
            board = layouts.build(name)
            built[name] = (board, R.load(board))
        return built[name]
    k = 0.5 if draft else 1.0
    W, H = int(1920 * k), int(1080 * k)
    spp = int(os.environ.get('COLDREAD_SPP', 36 if draft else 150))
    made = []

    def figure(name, entries, target, view, tag, scale=28, floor=FLOOR, exposure=0.8, samples=1.0):
        global SCALE
        if only and not any(o in name for o in only):
            return
        SCALE = scale
        azimuth, elevation, distance, fov, aperture = view
        cam = {'target': target, 'pos': orbit(target, azimuth, elevation, distance), 'fov': fov, 'aperture': aperture}
        png = trace(make_scene(name, entries(), cam, W, H, int(spp * samples), floor, (), exposure), name)
        compose(name + ('-draft' if draft else ''), png, W, H, tag)
        made.append(name)
    for name, title, focus in (('double', 'DOUBLE', (95.0, 92.0)), ('coldread', 'COLDREAD', (64.0, 140.0))):
        if not os.path.exists(os.path.join(os.path.dirname(HERE), 'layout', name + '.route.json')) or (only and not any(o.startswith(name) or o in name + '-' for o in only)):
            continue
        bw, bh = get(name)[0].width, get(name)[0].height
        big = max(bw, bh * 1.55)
        here = lambda n=name: get(n)      # noqa: E731
        front = lambda n=name: [Entry(get(n)[0], get(n)[1], (0.0, 0.0, 0.0))]      # noqa: E731
        figure(name + '-hero', front, [bw / 2.0, bh * 0.47, 3.0], (238, 36, big * 1.86, 24, 1.6), title + '   REV A')
        figure(name + '-front', front, [bw / 2.0, bh * 0.49, 0.0], (269.9, 86, big * 1.86, 24, 0.0), title + '   REV A   FRONT')
        figure(name + '-back', lambda n=name: [Entry(get(n)[0], get(n)[1], (0.0, 0.0, 0.0), back=True)], [bw / 2.0, bh / 2.0, 0.0], (264, 68, big * 1.95, 23, 0.4), title + '   REV A   BACK', floor=-1.6)
        figure(name + '-close', front, [focus[0], focus[1], 3.0], (246, 34, 120.0, 24, 1.3), title + '   REV A', scale=44, exposure=0.75)

        def exploded(n=name):
            board, route = get(n)
            gap = bw * LIFT
            out = [Entry(board, route, (0.0, 0.0, gap * 1.25), view=Parts(board)), Entry(board, route, (0.0, 0.0, 0.0), view=Bare(board, route))]
            sheet = 2
            for i, net in enumerate(board.plane_layers):
                out.append(Entry(board, route, (0.0, 0.0, -gap * (i + 1)), view=Sheet(board, route, 'tracks:%d' % sheet if net == 'SIG' else 'plane%d:%s' % (i, net))))
                sheet += net == 'SIG'
            out.append(Entry(board, route, (0.0, 0.0, -gap * (len(board.plane_layers) + 1)), view=Sheet(board, route, 'tracks:1')))
            return out
        levels = len(here()[0].plane_layers) + 1
        figure(name + '-exploded', exploded, [bw / 2.0, bh / 2.0, -bw * LIFT * (levels - 1.3) / 2.0], (236, 27, big * (1.75 + 0.23 * levels), 26, 0.0),
               title + '   PARTS, %d TRACK LAYERS, %d PLANES' % (here()[0].sheets, levels + 1 - here()[0].sheets), scale=16, floor=-bw * LIFT * (levels + 0.7), exposure=1.0)
    print('rendered: %s' % (', '.join(made) or 'nothing'))


if __name__ == '__main__':
    main()
