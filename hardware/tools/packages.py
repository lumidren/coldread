# -*- coding: utf-8 -*-
"""Packages: copper pads read from the KiCad footprints in hardware/coldread.pretty, and a 3D body for the renders.

The pads are what the router, the checker and KiCad all use. The bodies are drawn here from package dimensions and
are only for pictures.
"""
import math
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pcb_model as M  # noqa: E402
import sexpr as S  # noqa: E402
from pcb_model import (EPOXY, EPOXY_MARK, METAL, TIN, GOLD, FERRITE, Obj, Pad, Package, box, cbox, bevel, cylinder, cone, ring2d, text, flat, mix)  # noqa: E402

PRETTY = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'coldread.pretty')
TEENSY_GREEN, PICO_GREEN = '#1c5b34', '#0f4427'
EIA = {}
_files = {}


def footprint(name):
    """The parsed .kicad_mod file."""
    if name not in _files:
        with open(os.path.join(PRETTY, name + '.kicad_mod'), encoding='utf-8') as fh:
            _files[name] = S.parse(fh.read())[0]
    return _files[name]


def copper_pads(name):
    """Pads with copper, y pointing up. A rounded rectangle is taken as the full rectangle: never smaller than the real pad."""
    out, bare = [], 0
    for p in S.kids(footprint(name), 'pad'):
        layers = S.kid(p, 'layers')[1:]
        if not any(x.endswith('Cu') for x in layers):
            continue
        at, size = [float(v) for v in S.kid(p, 'at')[1:]], [float(v) for v in S.kid(p, 'size')[1:]]
        angle = math.radians(at[2] if len(at) > 2 else 0.0)
        drill, ox, oy = S.kid(p, 'drill'), 0.0, 0.0
        hole = 0.0
        if drill:
            off = S.kid(drill, 'offset')
            if off:
                ox, oy = float(off[1]), float(off[2])
            values = [v for v in drill[1:] if not isinstance(v, list) and v != 'oval']
            hole = float(values[0]) if values else 0.0
        w, h = size[0] / 2.0, size[1] / 2.0
        if p[3] == 'custom':                    # an anchor plus polygons: take the box round all of it
            pts = [(-w, -h), (w, h)]
            for g in S.kids(S.kid(p, 'primitives'), 'gr_poly'):
                pts += [(float(q[1]), float(q[2])) for q in S.kids(S.kid(g, 'pts'), 'xy')]
            for g in S.kids(S.kid(p, 'primitives'), 'gr_circle'):
                (cx, cy), (ex, ey) = [[float(v) for v in S.kid(g, k)[1:]] for k in ('center', 'end')]
                rad = math.hypot(ex - cx, ey - cy)
                pts += [(cx - rad, cy - rad), (cx + rad, cy + rad)]
            xs, ys = [q[0] for q in pts], [q[1] for q in pts]
            poly = [(min(xs), min(ys)), (max(xs), min(ys)), (max(xs), max(ys)), (min(xs), max(ys))]
        elif p[3] == 'circle':
            poly = [(x + ox, y + oy) for x, y in ring2d(0, 0, w, 20)]
        else:
            poly = [(-w + ox, -h + oy), (w + ox, -h + oy), (w + ox, h + oy), (-w + ox, h + oy)]
        c, s = math.cos(angle), math.sin(angle)
        poly = [(at[0] + x * c + y * s, -(at[1] - x * s + y * c)) for x, y in poly]
        number = p[1]
        if p[2] == 'np_thru_hole':
            bare += 1
            number = 'NP%d' % bare
        elif number == '':
            continue
        out.append(Pad(number, poly, th='thru' in p[2], drill=hole))
    return out


def fab(name):
    """The body outline on the Fab layer: x0, y0, x1, y1 with y up."""
    xs, ys = [], []
    for kind in ('fp_line', 'fp_rect', 'fp_poly'):
        for g in S.kids(footprint(name), kind):
            layer = S.kid(g, 'layer')
            if not layer or layer[1] != 'F.Fab':
                continue
            pts = [S.kid(g, 'start'), S.kid(g, 'end')] if kind != 'fp_poly' else S.kids(S.kid(g, 'pts'), 'xy')
            for q in pts:
                xs.append(float(q[1]))
                ys.append(-float(q[2]))
    return (min(xs), min(ys), max(xs), max(ys)) if xs else None


def court(name):
    xs, ys = [], []
    for kind in ('fp_line', 'fp_rect', 'fp_poly'):
        for g in S.kids(footprint(name), kind):
            layer = S.kid(g, 'layer')
            if not layer or layer[1] != 'F.CrtYd':
                continue
            pts = [S.kid(g, 'start'), S.kid(g, 'end')] if kind != 'fp_poly' else S.kids(S.kid(g, 'pts'), 'xy')
            for q in pts:
                xs.append(float(q[1]))
                ys.append(-float(q[2]))
    return (min(xs), min(ys), max(xs), max(ys)) if xs else None


def silk(name):
    """What the footprint prints on the top: polylines (points, width, filled), y up."""
    out = []
    f = footprint(name)
    for kind in ('fp_line', 'fp_poly', 'fp_circle', 'fp_arc', 'fp_rect'):
        for g in S.kids(f, kind):
            layer = S.kid(g, 'layer')
            if not layer or layer[1] != 'F.SilkS':
                continue
            stroke = S.kid(g, 'stroke')
            width = float(S.kid(stroke, 'width')[1]) if stroke else 0.12
            at = lambda k: (float(S.kid(g, k)[1]), -float(S.kid(g, k)[2]))      # noqa: E731,B023
            if kind == 'fp_line':
                pts = [at('start'), at('end')]
            elif kind == 'fp_rect':
                (x0, y0), (x1, y1) = at('start'), at('end')
                pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]
            elif kind == 'fp_poly':
                pts = [(float(q[1]), -float(q[2])) for q in S.kids(S.kid(g, 'pts'), 'xy')]
                pts.append(pts[0])
            elif kind == 'fp_circle':
                c, e = at('center'), at('end')
                pts = ring2d(c[0], c[1], math.hypot(e[0] - c[0], e[1] - c[1]), 32)
                pts.append(pts[0])
            else:
                pts = [at('start'), at('mid'), at('end')]
            fill = S.kid(g, 'fill')
            out.append((pts, width, bool(fill and fill[1] in ('solid', 'yes')) and kind != 'fp_line'))
    return out


# --------------------------------------------------------------------------
# Bodies
# --------------------------------------------------------------------------
def span(pads):
    xs = [p[0] for q in pads for p in q.poly]
    ys = [p[1] for q in pads for p in q.poly]
    return min(xs), min(ys), max(xs), max(ys)


def chip(pads, l, w, h, body, ends=TIN, mark=None, top=None):
    """A two-terminal chip, long along x, with its solder fillets."""
    e = min(0.28 * l, 0.6)
    o = [box(-l / 2, -w / 2, 0, -l / 2 + e, w / 2, h, ends, 'metal'), box(-l / 2 + e, -w / 2, 0.02, l / 2 - e, w / 2, h, body, top=top),
         box(l / 2 - e, -w / 2, 0, l / 2, w / 2, h, ends, 'metal')]
    if mark:
        text(o[1], 0, 0, h, mark, min(w * 0.55, (l - 2 * e) / (0.62 * max(3, len(mark)))), color='#e9edf2', weight=700)
    for s in (-1, 1):
        f = Obj()
        xa, xb, hz, wy = s * l / 2, s * (l / 2 + min(0.35, h * 0.8)), h * 0.7, w / 2
        f.face([(xa, -wy, hz), (xa, wy, hz), (xb, wy + 0.05, 0.0), (xb, -wy - 0.05, 0.0)], '#bfc5cc', 'metal', False)
        o.append(f)
    return o


def leads(pads, x0, y0, x1, y1, h, width=0.72):
    """A gull-wing lead from the body edge to every pad around it."""
    o = []
    for p in pads:
        xs, ys = [q[0] for q in p.poly], [q[1] for q in p.poly]
        a, b, c, d = min(xs), max(xs), min(ys), max(ys)
        if b - a >= d - c:
            lw = (d - c) * width
            cy = (c + d) / 2
            if (a + b) / 2 < (x0 + x1) / 2:
                o += [box((a + x0) / 2, cy - lw / 2, h * 0.45, x0 + 0.05, cy + lw / 2, h * 0.45 + 0.15, TIN, 'metal'),
                      box(a + 0.25, cy - lw / 2, 0, (a + x0) / 2 + 0.12, cy + lw / 2, 0.16, TIN, 'metal'),
                      box((a + x0) / 2, cy - lw / 2, 0, (a + x0) / 2 + 0.14, cy + lw / 2, h * 0.45 + 0.1, TIN, 'metal')]
            else:
                o += [box(x1 - 0.05, cy - lw / 2, h * 0.45, (b + x1) / 2, cy + lw / 2, h * 0.45 + 0.15, TIN, 'metal'),
                      box((b + x1) / 2 - 0.12, cy - lw / 2, 0, b - 0.25, cy + lw / 2, 0.16, TIN, 'metal'),
                      box((b + x1) / 2 - 0.14, cy - lw / 2, 0, (b + x1) / 2, cy + lw / 2, h * 0.45 + 0.1, TIN, 'metal')]
        else:
            lw = (b - a) * width
            cx = (a + b) / 2
            if (c + d) / 2 < (y0 + y1) / 2:
                o += [box(cx - lw / 2, (c + y0) / 2, h * 0.45, cx + lw / 2, y0 + 0.05, h * 0.45 + 0.15, TIN, 'metal'),
                      box(cx - lw / 2, c + 0.25, 0, cx + lw / 2, (c + y0) / 2 + 0.12, 0.16, TIN, 'metal')]
            else:
                o += [box(cx - lw / 2, y1 - 0.05, h * 0.45, cx + lw / 2, (d + y1) / 2, h * 0.45 + 0.15, TIN, 'metal'),
                      box(cx - lw / 2, (d + y1) / 2 - 0.12, 0, cx + lw / 2, d - 0.25, 0.16, TIN, 'metal')]
    return o


def moulded(name, pads, h, mark, mark2=None, rot=90, size=0.62, bevel_=0.15):
    x0, y0, x1, y1 = fab(name)
    b = bevel((x0 + x1) / 2, (y0 + y1) / 2, x1 - x0, y1 - y0, 0.1, h, bevel_, EPOXY)
    flat(b, ring2d(x0 + 0.55, y1 - 0.55, 0.22, 14), h, '#3d424a')
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    long_ = max(x1 - x0, y1 - y0) if rot else x1 - x0
    size = min(size, 0.86 * long_ / (0.62 * max(4, len(mark))))
    text(b, cx - (0.4 if mark2 else 0), cy, h, mark, size, rot=rot, weight=700)
    if mark2:
        text(b, cx + 0.75, cy, h, mark2, size * 0.75, rot=rot, opacity=0.8)
    return [b] + leads(pads, x0, y0, x1, y1, h)


def power_tab(name, pads, h, mark):
    """DPAK, D2PAK, SOT-223: a moulded body with a metal tab to the right."""
    x0, y0, x1, y1 = fab(name)
    tab = max(pads, key=lambda p: (max(q[0] for q in p.poly) - min(q[0] for q in p.poly)) * (max(q[1] for q in p.poly) - min(q[1] for q in p.poly)))
    a = [q[0] for q in tab.poly]
    bx1 = x1 - (1.1 if h > 2 else 0.0)
    b = bevel((x0 + bx1) / 2, (y0 + y1) / 2, bx1 - x0, y1 - y0, 0.1, h, 0.2, EPOXY)
    text(b, (x0 + bx1) / 2, (y0 + y1) / 2, h, mark, min(1.1, 0.84 * (y1 - y0) / (0.62 * max(4, len(mark)))), rot=90, weight=700)
    o = [b, box(bx1 - 0.3, y0 + 0.5, 0.0, min(x1 + 0.1, max(a) - 0.3), y1 - 0.5, 0.5 if h > 2 else 0.25, TIN, 'metal')]
    return o + leads([p for p in pads if p is not tab], x0, y0, x1, y1, min(h, 2.0), 0.7)


def terminal(name, pads, h=10.6):
    """Phoenix MKDS 1,5 screw terminal: a green body, wires enter from the front (below), screws on top."""
    x0, y0, x1, y1 = fab(name)
    green, top = '#2f8a4d', '#37985a'
    b = bevel((x0 + x1) / 2, (y0 + y1) / 2 - 0.0, x1 - x0, y1 - y0, 0, h, 1.2, green, top=top)
    o = [b]
    for p in pads:
        cx = p.center[0]
        o.append(cylinder(cx, p.center[1], 1.9, h, h + 0.02, '#17351f', n=28))
        o.append(cylinder(cx, p.center[1], 1.65, h + 0.02, h + 0.1, '#c9ced6', top='#d3d8de', mat='metal', n=28))
        flat(o[-1], [(cx - 1.4, p.center[1] - 0.22), (cx + 1.4, p.center[1] - 0.22), (cx + 1.4, p.center[1] + 0.22), (cx - 1.4, p.center[1] + 0.22)], h + 0.1, '#3a3d42')
        o.append(box(cx - 1.7, y0 - 0.02, 1.6, cx + 1.7, y0 + 0.5, 6.2, '#0c130e'))
    return o


def header(pads, h=2.5, pin=6.0, socket=False):
    o = []
    for i, p in enumerate(pads):
        x, y = p.center
        if socket:
            b = cbox(x, y, 2.5, 2.54, 0, 8.5, '#16171a', top='#1e2024')
            flat(b, [(x - 0.5, y - 0.5), (x + 0.5, y - 0.5), (x + 0.5, y + 0.5), (x - 0.5, y + 0.5)], 8.5, '#050506')
            o.append(b)
        else:
            o.append(bevel(x, y, 2.5, 2.5, 0, h, 0.2, '#25262b', top='#2b2c31'))
            o.append(cbox(x, y, 0.64, 0.64, h, h + pin, GOLD, mat='metal', top='#f0d27a'))
    return o


def pico():
    """Raspberry Pi Pico 2, 51 x 21 mm, soldered flat. USB end at +y."""
    z0, top = 0.05, 1.05
    pcb = box(-10.5, -25.5, z0, 10.5, 25.5, top, PICO_GREEN, top='#0d4329')
    for i in range(20):
        y = 24.13 - i * 2.54
        for sx in (-1, 1):
            x = sx * 8.89
            flat(pcb, ring2d(x, y, 0.82, 16), top, GOLD)
            flat(pcb, [(x, y - 0.55), (sx * 10.5, y - 0.55), (sx * 10.5, y + 0.55), (x, y + 0.55)], top, GOLD)
            flat(pcb, ring2d(x, y, 0.5, 14), top, '#0c1612')
    for sx in (-1, 1):
        for sy in (-1, 1):
            flat(pcb, ring2d(sx * 5.7, sy * 23.5, 1.05, 20), top, '#0c1612')
    text(pcb, -5.9, -8.0, top, 'Raspberry Pi Pico 2', 1.25, color='#e9efe9', rot=90, weight=700, family='sans')
    usb = bevel(0, 23.9, 7.6, 5.7, top, top + 2.6, 0.25, METAL, mat='metal', top='#d3d8de')
    ic = bevel(0, -3.2, 7.0, 7.0, top, top + 0.9, 0.08, EPOXY)
    text(ic, 0, -2.6, top + 0.9, 'RP2350A', 0.95, weight=700)
    flash = bevel(0.2, 6.6, 3.0, 2.0, top, top + 0.6, 0.05, EPOXY)
    xtal = bevel(4.6, 2.6, 2.5, 3.2, top, top + 0.7, 0.1, METAL, mat='metal', top='#d6dae0')
    boot = bevel(-3.6, 12.4, 3.5, 4.3, top, top + 1.4, 0.1, '#d9d4c4')
    cap = cylinder(-3.6, 12.4, 1.1, top + 1.4, top + 2.0, '#f3efe3', n=20)
    reg = bevel(4.2, 13.4, 2.0, 2.0, top, top + 0.8, 0.05, EPOXY)
    coil = bevel(3.9, 9.6, 2.5, 2.0, top, top + 1.0, 0.1, FERRITE)
    smalls = [cbox(x, y, 1.0, 0.5, top, top + 0.5, '#b78a58') for x, y in ((-4.5, 6.2), (-4.5, 4.8), (4.8, -9.2), (-4.9, -9.8), (0, 2.4), (-2.2, 9.2), (6.2, 17.0), (1.4, 16.6))]
    return [pcb, usb, ic, flash, xtal, boot, cap, reg, coil] + smalls


def teensy(z):
    """Teensy 4.1, 60.96 x 17.78 mm, on sockets, long along y with USB at +y. Drawn at height z; centred on the board's middle."""
    top = z + 1.57
    pcb = box(-8.89, -30.48, z, 8.89, 30.48, top, TEENSY_GREEN, top='#174d2b')
    for i in range(24):
        y = 29.21 - i * 2.54
        for sx in (-1, 1):
            flat(pcb, ring2d(sx * 7.62, y, 0.85, 16), top, GOLD)
    pins = [cbox(sx * 7.62, 29.21 - i * 2.54, 0.64, 0.64, top, top + 0.9, GOLD, mat='metal', top='#f0d27a') for i in range(24) for sx in (-1, 1)]
    usb = bevel(0, 28.3, 7.6, 5.6, top, top + 2.6, 0.25, METAL, mat='metal', top='#d3d8de')
    ic = bevel(0, 4.5, 12.0, 12.0, top, top + 1.2, 0.1, EPOXY)
    text(ic, 0, 5.6, top + 1.2, 'i.MX RT1062', 1.35, weight=700)
    text(ic, 0, 3.2, top + 1.2, 'Cortex-M7', 1.0, opacity=0.8)
    boot = bevel(0.3, 17.4, 4.0, 4.0, top, top + 0.8, 0.06, EPOXY)
    flash = bevel(-2.4, -7.2, 5.3, 5.2, top, top + 1.6, 0.1, EPOXY)
    sd = bevel(0, -22.8, 12.0, 14.4, top, top + 1.5, 0.15, METAL, mat='metal', top='#cfd4da')
    btn = cylinder(0, -13.0, 1.5, top, top + 1.9, '#e8e3d5', n=24)
    smalls = [cbox(x, y, 1.0, 0.5, top, top + 0.5, '#b78a58') for x, y in ((-5, 13), (5, 13), (5, -3.6), (-5, -3.0), (4.5, -7), (3, 22), (-4, 22), (4.6, -9))]
    return [pcb, usb, ic, boot, flash, sd, btn] + pins + smalls


CAP = '#b78a58'
LED = {'RED': '#ff4b3e', 'GREEN': '#3ddc84', 'AMBER': '#ffb02e', 'BLUE': '#4aa3ff'}


def value_mark(v):
    """What is printed on a 1 % chip resistor: three digits and a power of ten, or R for a point."""
    v = v.split()[0]
    mult = {'k': 1e3, 'M': 1e6, 'R': 1.0, 'm': 1e-3}
    for u, m in mult.items():
        if v.endswith(u):
            x = float(v[:-1]) * m
            break
    else:
        return None
    if x < 1:
        return 'R%03d' % round(x * 1000)
    if x < 100:
        return ('%.1f' % x).replace('.', 'R')
    p = 0
    while x >= 1000 - 1e-6:
        x /= 10.0
        p += 1
    return '%d%d' % (round(x), p)


def make_package(part, lit=False):
    name = part.footprint.split(':')[-1]
    pads = copper_pads(name)
    mark = getattr(part, 'mark', None) or part.value
    o = []
    if name.startswith('R_0603'):
        o = chip(pads, 1.6, 0.8, 0.45, '#17181b', mark=value_mark(part.value))
    elif name.startswith('R_1206'):
        o = chip(pads, 3.2, 1.6, 0.55, '#17181b', mark=value_mark(part.value))
    elif name.startswith('R_2512'):
        o = chip(pads, 6.3, 3.2, 0.6, '#17181b', mark=value_mark(part.value))
    elif name.startswith('R_Array'):
        o = [box(-0.8, -1.6, 0.02, 0.8, 1.6, 0.5, '#17181b')] + [cbox(p.center[0] * 0.78, p.center[1], 0.35, 0.34, 0, 0.5, TIN, mat='metal') for p in pads]
    elif name.startswith('C_0603'):
        o = chip(pads, 1.6, 0.8, 0.8, CAP)
    elif name.startswith('C_0805'):
        o = chip(pads, 2.0, 1.25, 1.1, CAP)
    elif name.startswith('C_1206'):
        o = chip(pads, 3.2, 1.6, 1.5, '#a87c50')
    elif name.startswith('Fuse'):
        x0, y0, x1, y1 = fab(name)
        o = chip(pads, x1 - x0, y1 - y0, 1.0, '#3b6b46', mark=part.value)
    elif name.startswith('LED_0805'):
        c = LED.get(part.value.split()[0], '#ffffff')
        o = chip(pads, 2.0, 1.25, 0.6, '#f2f4f6', top=mix('#ffffff', c, 0.45))
        lens = cbox(0, 0, 1.0, 0.95, 0.6, 0.72, c if lit else mix('#f4f6f8', c, 0.55), mat='emit' if lit else 'plastic')
        if lit:
            lens.glows.append(((0, 0, 1.0), c, 3.0))
        o.append(lens)
    elif name.startswith('D_SM'):
        x0, y0, x1, y1 = fab(name)
        h = 2.3
        b = bevel(0, 0, x1 - x0, y1 - y0, 0.1, h, 0.25, '#2a2c31')
        flat(b, [(x0 + 0.5, y0 + 0.35), (x0 + 1.0, y0 + 0.35), (x0 + 1.0, y1 - 0.35), (x0 + 0.5, y1 - 0.35)], h, '#c9ced6', 0.95)
        text(b, 0.45, 0, h, mark, min(0.9, (x1 - x0) * 0.13), weight=700)
        o = [b] + [cbox(p.center[0] * 0.92, 0, 1.3, (y1 - y0) * 0.55, 0, 0.3, TIN, mat='metal') for p in pads]
    elif name.startswith('CP_Elec'):
        x0, y0, x1, y1 = fab(name)
        h = 10.5
        r = (y1 - y0) / 2 - 0.15
        o = [bevel(0, 0, x1 - x0, y1 - y0, 0, 1.2, 0.3, '#1b1c1f'), cylinder(0, 0, r, 1.2, h - 0.5, '#c4cad2', top='#cfd5dc', mat='metal', n=48),
             cone(0, 0, r, r * 0.93, h - 0.5, h, '#c9cfd7', top='#d5dae0', mat='metal', n=48)]
        k = [q for q in ring2d(0, 0, r * 0.92, 48) if q[0] > r * 0.35]
        flat(o[-1], k, h, '#1d1f23')
        text(o[-1], -1.2, 1.0, h, part.value.split()[0], 1.5, color='#1d1f23', weight=700)
        text(o[-1], -1.2, -1.2, h, part.value.split()[-1], 1.3, color='#1d1f23', weight=700)
    elif name.startswith('L_12x12'):
        b = bevel(0, 0, 12.0, 12.0, 0.05, 6.0, 0.9, FERRITE, top='#3b3e45')
        flat(b, ring2d(0, 0, 4.3, 40), 6.0, '#2b2d32')
        text(b, 0, 0, 6.0, mark, 2.0, color='#c3c8cf', weight=700)
        o = [b]
    elif name in ('SOT-23', 'SOT-23-5'):
        o = moulded(name, pads, 1.05, mark[:6], rot=90, size=0.5, bevel_=0.1)
    elif name.startswith(('TSSOP', 'SOIC')):
        o = moulded(name, pads, 1.0 if name.startswith('TSSOP') else 1.6, mark, getattr(part, 'mark2', None), size=0.72)
    elif name.startswith('TO-252'):
        o = power_tab(name, pads, 2.3, mark)
    elif name.startswith('TO-263'):
        o = power_tab(name, pads, 4.4, mark)
    elif name.startswith('SOT-223'):
        o = power_tab(name, pads, 1.6, mark)
    elif name.startswith('ST_MultiPowerSO'):
        o = moulded(name, pads[:30], 2.35, mark, 'ST', rot=0, size=1.5)
    elif name.startswith('TerminalBlock'):
        o = terminal(name, pads)
    elif name.startswith('PinSocket'):
        o = header(pads, socket=True)
    elif name.startswith('PinHeader'):
        o = header(pads)
        if getattr(part, 'shunt', False):
            a, b = pads[0].center, pads[1].center
            o.append(bevel((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, 2.4, 4.9, 2.6, 8.6, 0.3, '#b3262a', top='#c22d31'))
    elif name.startswith('RaspberryPi'):
        o = pico()
    elif name.startswith('SW_SPST'):
        o = [bevel(0, 0, 5.2, 5.2, 0, 1.5, 0.3, '#c3c8cf', mat='metal', top='#d2d6dc'), cylinder(0, 0, 1.5, 1.5, 2.2, '#17181b', n=28)]
    elif name.startswith('TestPoint'):
        o = []
    else:
        raise ValueError('no body for ' + name)
    small = name.startswith(('R_0', 'R_1', 'C_', 'R_Array', 'LED', 'Fuse_1'))
    outline = None
    if o and not name.startswith('RaspberryPi'):
        c = court(name)
        outline = (c[0] + 0.1, c[1] + 0.1, c[2] - 0.1, c[3] - 0.1) if c else None
    pin1 = None
    if outline and not small and pads:
        p = pads[0].center
        pin1 = (outline[0] - 0.35, p[1]) if abs(p[0] - outline[0]) < abs(p[1] - outline[3]) else (p[0], outline[3] + 0.35)
    return Package(o, pads, outline=outline, pin1=pin1)


M.make_package = make_package
