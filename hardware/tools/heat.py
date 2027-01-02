# -*- coding: utf-8 -*-
"""How warm the two boards get, and what the ground plane carries. About a minute, Python only.

    python3 hardware/tools/heat.py           calculate, write docs/results/heat.json, hardware/HEAT.md and docs/img/heat.svg
    python3 hardware/tools/heat.py --check   calculate again and fail if the stored result differs or a limit is broken

Three things must hold: a four-cylinder engine in still air, the hottest engine with a fan, and the worst wiring with a plate.

The board is cut into squares of 2 mm. Copper and glass fibre carry heat from square to square, both faces give it to
still air. A part sits on top, behind the resistance of its own case and of the 0.2 mm of glass fibre under its tab.
Nothing here was measured on a board. The currents come from simulated engines (docs/results/currents.json), the
ratings from the makers' documents named in PARTS.md. Every assumption is in ASSUMED and is printed in HEAT.md.
"""
import json
import math
import multiprocessing
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import layouts  # noqa: E402
import pcb_route as R  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(HERE))
CURRENTS = os.path.join(ROOT, 'docs', 'results', 'currents.json')
RESULT = os.path.join(ROOT, 'docs', 'results', 'heat.json')
PAGE = os.path.join(ROOT, 'hardware', 'HEAT.md')
PICTURE = os.path.join(ROOT, 'docs', 'img', 'heat.svg')

D = 2.0                     # mm, side of a square
K_CU, K_FR4, K_ALONG = 390.0, 0.3, 0.8      # W/mK: copper, glass fibre through the board, glass fibre along it
K_MOULD = 0.8               # W/mK, the plastic of a package
RHO = 1.72e-8 * 1.25        # ohm metre, copper at about 85 C
OUTER, INNER = 35e-6, 17.5e-6       # m of copper
SLUG = 0.5e-3                # m, the metal tab inside a power package (0.5 mm class in the makers' drawings)
UNDER_TAB = 0.2e-3          # m of glass fibre from the top copper to the first plane
ROOM = 25.0
BOARD_MOST = 105.0          # C, this project's own limit: ordinary board material softens near 130
CLAMP, BATTERY = 360.0, 14.4
LEAK = 0.2                  # share of a coil's energy that ends in the switch although the plug fires

ASSUMED = [
    'Still air at %d C round a board that lies flat and open. Air and radiation follow the usual textbook rules for a warm plate.' % ROOM,
    'Copper of 35 micrometres outside and 17.5 inside, and 0.2 mm of glass fibre under the top layer. Order the boards that way.',
    'A fifth of a coil\'s energy ends in the switch even when the plug fires. Nobody has measured this.',
    'The switch loses 0.95 V plus 0.07 V per ampere. That is ST\'s typical curve at 100 C, raised by the ratio between its limit and its typical value (1.7 to 1.35 V).',
    'Teensy 150 mA, each Pico 50 mA, CAN 70 mA, sensors as much as their 0.5 A fuse lets through. The Pico figure is about four times what its maker lists for small programs. The Teensy and CAN figures were not read from a document.',
    'Parts do not warm each other through the air. Terminals, sockets and the battery wires are left out.',
]


def air(rise_mean, rise_here, side, wind=0.0):
    """W/m2K off both faces of a flat board: the textbook rules for a warm plate in still air and for air blown along it
    (metres a second, the slower faces taken as equal), and radiation."""
    still = (1.32 + 0.59) * (max(rise_mean, 1.0) / (side * 1e-3)) ** 0.25
    blown = 2 * 0.664 * 0.89 * 0.028 / (side * 1e-3) * math.sqrt(wind * side * 1e-3 / 1.9e-5)
    t0, t = 273.15 + ROOM, 273.15 + ROOM + max(rise_here, 0.0)
    return max(still, blown) + 2 * 0.9 * 5.67e-8 * (t * t + t0 * t0) * (t + t0)


class Sheet(object):
    """A flat sheet of squares. Solves: flow between squares + loss to the surroundings = what is put in."""

    def __init__(self, nx, ny, d=D):
        self.nx, self.ny, self.n, self.d = nx, ny, nx * ny, d
        self.g = [0.0] * self.n             # conductance of a square, side to side
        self.loss = [0.0] * self.n          # conductance to the surroundings

    def at(self, x, y):
        return min(max(int(y / self.d), 0), self.ny - 1) * self.nx + min(max(int(x / self.d), 0), self.nx - 1)

    def warm(self, put, side, wind=0.0, plate=None):
        """The rise above the room, with the air and the radiation that go with it. `plate` is (squares, W/m2K from the
        planes to the metal, K/W from the metal to the air)."""
        rise, metal = [30.0] * self.n, 0.0
        cell = (self.d * 1e-3) ** 2
        for _ in range(40):
            mean = sum(rise) / self.n
            self.loss = [air(mean, t, side, wind) * cell for t in rise]
            push = put
            if plate:
                squares, through, sink = plate
                push = list(put)
                for k in squares:
                    self.loss[k] = self.loss[k] * 0.5 + through * cell      # its lower face no longer meets the air
                    push[k] += through * cell * metal
            new = self.solve(push, start=rise)
            moved = max(abs(a - b) for a, b in zip(new, rise))
            rise = new
            if plate:
                flow = sum(through * cell * (rise[k] - metal) for k in squares)
                moved = max(moved, abs(sink * flow - metal))
                metal += 0.5 * (sink * flow - metal)
            if moved < 0.2:
                break
        self.metal = metal
        return rise

    def solve(self, put, tol=1e-6, start=None):
        nx, n, g = self.nx, self.n, self.g
        east = [0.0 if (k % nx) == nx - 1 or not (g[k] and g[k + 1]) else 2 * g[k] * g[k + 1] / (g[k] + g[k + 1]) for k in range(n)]
        south = [0.0 if k + nx >= n or not (g[k] and g[k + nx]) else 2 * g[k] * g[k + nx] / (g[k] + g[k + nx]) for k in range(n)]
        diag = [self.loss[k] + east[k] + south[k] + (east[k - 1] if k % nx else 0.0) + (south[k - nx] if k >= nx else 0.0) or 1.0 for k in range(n)]

        def times(v):
            out = [a * b for a, b in zip(diag, v)]
            for k in range(n - 1):
                e = east[k]
                if e:
                    out[k] -= e * v[k + 1]
                    out[k + 1] -= e * v[k]
            for k in range(n - nx):
                s = south[k]
                out[k] -= s * v[k + nx]
                out[k + nx] -= s * v[k]
            return out
        goal = tol * tol * sum(a * a / b for a, b in zip(put, diag))
        x = list(start) if start else [0.0] * n
        r = [a - b for a, b in zip(put, times(x))] if start else list(put)
        z = [a / b for a, b in zip(r, diag)]
        p, rz = list(z), sum(a * b for a, b in zip(r, z))
        for _ in range(6000):
            if rz <= goal:
                break
            q = times(p)
            a = rz / sum(u * v for u, v in zip(p, q))
            x = [u + a * v for u, v in zip(x, p)]
            r = [u - a * v for u, v in zip(r, q)]
            z = [u / v for u, v in zip(r, diag)]
            new = sum(u * v for u, v in zip(r, z))
            p = [u + new / rz * v for u, v in zip(z, p)]
            rz = new
        else:
            raise SystemExit('the solver did not settle')
        self.east, self.south = east, south
        return x


# ---------------------------------------------------------------- the boards

def spread(sheet, cover, x0, y0, x1, y1, amount=1.0):
    """Adds the share of every square that a rectangle covers."""
    d = sheet.d
    for j in range(max(int(y0 / d), 0), min(int(y1 / d), sheet.ny - 1) + 1):
        for i in range(max(int(x0 / d), 0), min(int(x1 / d), sheet.nx - 1) + 1):
            w = min(x1, (i + 1) * d) - max(x0, i * d)
            h = min(y1, (j + 1) * d) - max(y0, j * d)
            if w > 0 and h > 0:
                cover[j * sheet.nx + i] += amount * w * h / (D * d)


def copper(board, route, sheet, inner=INNER):
    """Equivalent thickness of copper in every square: (all nets, ground only), in metres."""
    n = sheet.n
    holes = [0.0] * n                       # what the clearance holes take from a plane
    for x, y, _net in route.vias:
        holes[sheet.at(x, y)] += math.pi * 0.55 ** 2 / (D * D)
    for pad in board.pads():
        if pad.th:
            holes[sheet.at(*pad.center)] += math.pi * 1.1 ** 2 / (D * D)
    left = [max(0.25, 1.0 - h) for h in holes]
    planes = [p for p in board.plane_layers if p != 'SIG']
    everything = [inner * len(planes) * v for v in left]
    ground = [inner * planes.count('GND') * v for v in left]
    for layer in (0, 1):
        cover = [0.0] * n
        for rect in route.pours.get('GND', {}).get(layer, ()):
            x0, y0, x1, y1 = rect[:4]
            spread(sheet, cover, x0, y0, x1, y1)
        for k, c in enumerate(cover):
            everything[k] += OUTER * min(c, 1.0)
            ground[k] += OUTER * min(c, 1.0) * 0.5      # cut up by tracks: counted for half
    for layer, pts, width, _net in route.tracks:
        for (xa, ya), (xb, yb) in zip(pts, pts[1:]):
            length = math.hypot(xb - xa, yb - ya)
            steps = max(1, int(length / (D / 2)))
            for s in range(steps):
                t = (s + 0.5) / steps
                everything[sheet.at(xa + (xb - xa) * t, ya + (yb - ya) * t)] += (OUTER if layer < 2 else inner) * 0.5 * length / steps * width / (D * D)
    return everything, ground


def thermal(board, route, inner=INNER):
    sheet = Sheet(int(math.ceil(board.width / D)), int(math.ceil(board.height / D)))
    everything, ground = copper(board, route, sheet, inner)
    sheet.g = [K_CU * t + K_ALONG * 1.6e-3 for t in everything]
    for p in board.placed:                  # the metal of a power package spreads heat too
        for pin in SLUGS.get(p.part.key, ()):
            cover = [0.0] * sheet.n
            spread(sheet, cover, *box(p, pin))
            sheet.g = [g + K_CU * SLUG * c for g, c in zip(sheet.g, cover)]
    sheet.side = (board.width + board.height) / 2.0
    return sheet, ground


def box(placed, pin):
    pad = max((q for q in placed.pads if q.pin == pin), key=lambda q: (max(x for x, _ in q.poly) - min(x for x, _ in q.poly)) * (max(y for _, y in q.poly) - min(y for _, y in q.poly)))
    xs, ys = [x for x, _ in pad.poly], [y for _, y in pad.poly]
    return min(xs), min(ys), max(xs), max(ys)


def under(rect):
    """Resistance through the glass fibre under a tab, K/W, with the heat spreading at 45 degrees."""
    w, h = [(b - a) * 1e-3 + 2 * UNDER_TAB for a, b in ((rect[0], rect[2]), (rect[1], rect[3]))]
    return UNDER_TAB / (K_FR4 * w * h)


def put_in(sheet, put, rect, watts):
    cover = [0.0] * sheet.n
    spread(sheet, cover, *rect)
    total = sum(cover)
    for k, c in enumerate(cover):
        if c:
            put[k] += watts * c / total


# ---------------------------------------------------------------- what makes heat

def on_watts(o):
    return 0.95 * o['mean_a'] + 0.070 * o['mean_sq']


def switch_watts(o, plug_off=False):
    """Heat in one output switch: while closed, and when it opens."""
    if o['load'] == 'coil':
        return on_watts(o) + o['joule_s'] * (1.0 if plug_off else LEAK)
    return on_watts(o) + o['joule_s'] * CLAMP / (CLAMP - BATTERY)


def cases(engines):
    """What the eighteen outputs do: [(name, words, outputs)]."""
    pick = lambda load: max((o for e in engines for o in e['outputs'] if o['load'] == load), key=switch_watts)      # noqa: E731
    hot = max(engines, key=lambda e: sum(switch_watts(o) for o in e['outputs']))
    nothing = {'load': 'open', 'mean_a': 0.0, 'mean_sq': 0.0, 'joule_s': 0.0, 'peak_a': 0.0, 'pulse_j': 0.0, 'opens': 0}
    four = max((e for e in engines if e['cylinders'] == 4), key=lambda e: sum(switch_watts(o) for o in e['outputs']))
    worst = [dict(pick('coil')) for _ in range(8)] + [dict(pick('injector')) for _ in range(8)] + [dict(pick('other')), nothing]
    apart = [dict(worst[k // 2 + (8 if k % 2 else 0)]) for k in range(16)] + worst[16:]
    off = [dict(o) for o in worst]
    off[3]['plug_off'] = True
    return [('four', 'The hottest four-cylinder engine: %s at %d rpm' % (four['label'].split(': ')[1], four['rpm']), four['outputs']),
            ('engine', 'The hottest engine of the %d that ran: %s at %d rpm' % (len(engines), hot['label'].split(': ')[1], hot['rpm']), hot['outputs']),
            ('packed', 'Eight of the hottest coil side by side, then eight of the hottest injector', worst),
            ('apart', 'The same sixteen, coil and injector in turn', apart),
            ('plug_off', 'Side by side again, and the plug wire of coil 4 has fallen off', off)]


def supplies(volts_in):
    """Currents and losses in the supply parts of COLDREAD. Returns rows of (role, what, watts, how)."""
    vbat = volts_in - 0.5
    chips5 = 18 * 0.26e-3 + 10 * 2.5e-3 + 12 * 0.8e-3 + 5 * 3.1e-3 + 2.5e-3
    i33 = 24 * 1.4e-3 + 36 * 3.3 / 4700 + 6e-3
    i5 = 0.150 + 0.070 + 0.5 + chips5 + i33
    i5s = 0.050 + 4 * 3.1e-3 + 18 * 1.5e-3 + 2.5e-3 + 6e-3
    duty = 5.0 / vbat
    buck = vbat * 0.010 + duty * i5 * 1.5
    i_in = (5.0 * i5 + buck + (1 - duty) * i5 * 0.5) / vbat + i5s + 0.006
    return dict(i5=i5, i33=i33, i5s=i5s, i_in=i_in, buck=buck, d_buck=(1 - duty) * i5 * 0.5, reg_s=(vbat - 5.0) * i5s + vbat * 0.006, ldo=1.7 * i33, d_in=0.5 * i_in,
                spread=5.0 * (i5 - 0.5 - i33) + 3.3 * i33 + 5.0 * i5s)


SLUGS = {'IGBT': ('2',), 'LM2596S': ('3',), 'L78M05': ('2',), 'VNH5019': ('31', '32', '33')}
# part: resistance from the chip to the tab, and the most the chip may reach (makers' documents)
CASE = {'IGBT': (1.0, 175.0), 'LM2596S': (2.0, 125.0), 'L78M05': (5.0, 125.0), 'VNH5019': (1.7, 150.0)}
# small parts: resistance to the air on a small board, and the most the chip may reach
SMALL = {'B340A': (140.0, 150.0), 'FMMT459': (200.0, 150.0)}


# ways to cool the board: words, wind in m/s, inner copper in m, plate under the switches
COOLING = [('still', 'Still air', 0.0, INNER, False), ('fan', 'A fan, 2 metres a second along the board', 2.0, INNER, False),
           ('copper', 'The same 2 metres a second, and inner copper of 35 micrometres', 2.0, 2 * INNER, False), ('plate', 'Still air, and a finned plate of 1 K/W under the switches', 0.0, INNER, True)]
PAD = 1.0e-3 / 3.0          # m2K/W, a 1 mm pad of 3 W/mK between board and plate
PLATE_K_PER_W = 1.0


def one_run(job):
    """One case with one way of cooling. Runs in a process of its own."""
    name, how = job
    engines = load_engines()
    words, outputs = [(w, o) for n, w, o in cases(engines) if n == name][0]
    _k, how_words, wind, inner, plate = [c for c in COOLING if c[0] == how][0]
    board = layouts.build('coldread')
    route = R.load(board)
    sheet, _ground = thermal(board, route, inner)
    roles = board.design.roles
    placed = dict((p.ref, p) for p in board.placed)
    sup, bridge = supplies(BATTERY), bridge_watts()
    put = [sup['spread'] / sheet.n] * sheet.n
    spots = []                              # (label, part key, watts, rect)
    for n, o in enumerate(outputs, 1):
        c = roles['ch'][n]
        w = switch_watts(o, o.get('plug_off', False))
        spots.append(('output %d, %s' % (n, o['load']), 'IGBT', w, box(placed[c['q']], '2')))
        put_in(sheet, put, box(placed[c['q']], '2'), w)
        put[sheet.at(placed[c['rs']].cx, placed[c['rs']].cy)] += 0.020 * o['mean_sq']
    for role, key, pin in (('buck', 'LM2596S', '3'), ('reg_s', 'L78M05', '2')):
        rect = box(placed[roles[role]], pin)
        spots.append((role, key, sup[role], rect))
        put_in(sheet, put, rect, sup[role])
    rect = box(placed[roles['etb'][0]], '31')
    spots.append(('throttle bridge, motor held at the stop', 'VNH5019', bridge, rect))
    put_in(sheet, put, rect, bridge)
    for role in ('d_buck', 'd_in', 'ldo'):
        put[sheet.at(placed[roles[role]].cx, placed[roles[role]].cy)] += sup[role]
    bus = battery_bus(board, route, roles, placed, outputs, sheet, put)
    under_switches = None
    if plate:
        tabs = [box(placed[roles['ch'][n]['q']], '2') for n in range(1, 19)]
        x0, y0, x1, y1 = min(t[0] for t in tabs) - 3, min(t[1] for t in tabs) - 12, max(t[2] for t in tabs) + 3, max(t[3] for t in tabs) + 2
        cover = [0.0] * sheet.n
        spread(sheet, cover, x0, y0, x1, y1)
        under_switches = ([k for k, c in enumerate(cover) if c > 0.5], 1.0 / (1.2e-3 / K_FR4 + PAD), PLATE_K_PER_W)
    rise = sheet.warm(put, sheet.side, wind, under_switches)
    if not plate:
        lost = sum(a * b for a, b in zip(rise, sheet.loss))
        assert abs(lost - sum(put)) < 1e-2 * sum(put), 'heat went missing: %.3f in, %.3f out' % (sum(put), lost)
    rows = []
    for label, key, w, rect in spots:
        cover = [0.0] * sheet.n
        spread(sheet, cover, *rect)
        here = sum(a * b for a, b in zip(rise, cover)) / sum(cover)
        case, top = CASE[key]
        rows.append({'what': label, 'part': key, 'watts': round(w, 2), 'board_c': round(ROOM + here, 1), 'chip_c': round(ROOM + here + w * (case + under(rect)), 1), 'most_c': top})
    for label, role in (('input diode', 'd_in'), ('regulator diode', 'd_buck')):
        p = placed[roles[role]]
        rows.append({'what': label, 'part': 'B340A', 'watts': round(sup[role], 2), 'board_c': round(ROOM + rise[sheet.at(p.cx, p.cy)], 1),
                     'chip_c': round(ROOM + rise[sheet.at(p.cx, p.cy)] + sup[role] * SMALL['B340A'][0], 1), 'most_c': SMALL['B340A'][1]})
    hot = max((r for r in rows if r['part'] == 'IGBT'), key=lambda r: r['chip_c'])
    room = ROOM + min([r['most_c'] - 25.0 - r['chip_c'] for r in rows] + [BOARD_MOST - ROOM - max(rise)])
    return name, how, {'words': words, 'cooling': how_words, 'total_w': round(sum(put), 1), 'switches_w': round(sum(r['watts'] for r in rows if r['part'] == 'IGBT'), 1),
                       'board_mean_c': round(ROOM + sum(rise) / sheet.n, 1), 'board_max_c': round(ROOM + max(rise), 1), 'hottest_switch': hot, 'rows': rows, 'bus': bus, 'room_max_c': round(room)}, rise


def load_engines():
    with open(CURRENTS, encoding='utf-8') as fh:
        return json.load(fh)['worst_second']


def bridge_watts():
    return (12.0 / 2.5) ** 2 * (26.5e-3 + 11.5e-3) + 0.008 * BATTERY


def rest(_job):
    """What needs no heat map: the ground planes, DOUBLE and the trials."""
    engines = load_engines()
    board = layouts.build('coldread')
    sheet, ground = thermal(board, R.load(board))
    placed = dict((p.ref, p) for p in board.placed)
    return 'rest', None, {'ground': ground_plane(sheet, ground, board.design.roles, placed, [o for name, _w, o in cases(engines) if name == 'packed'][0]), 'double': double(), 'trials': trials()}, None


def work(job):
    return rest(job) if job[0] == 'rest' else one_run(job)


def rms(outputs):
    """Of the sum of currents that do not move together."""
    mean = sum(o['mean_a'] for o in outputs)
    return math.sqrt(mean ** 2 + sum(max(0.0, o['mean_sq'] - o['mean_a'] ** 2) for o in outputs))


def battery_bus(board, route, roles, placed, outputs, sheet, put):
    """The 12 V strip along the output terminals, fed from the left plug alone. Two layers, 3 mm each."""
    left = [p for p in placed[roles['j_batt'][0]].pads if p.net == 'BATT']
    y = placed[roles['j_out'][0]].pads[0].center[1]
    taps = []
    for n in range(1, 19):
        pad = [q for q in placed[roles['j_out'][(n - 1) // 3]].pads if q.net == 'OUT%d' % n][0]
        taps.append((pad.center[0], outputs[n - 1]))
    taps.sort(key=lambda t: t[0])
    x, drop, watts = left[0].center[0], 0.0, 0.0
    per_mm = RHO * 1e-3 / (2 * 3.0e-3 * OUTER)
    for k, (tx, _o) in enumerate(taps):
        beyond = [o for _x, o in taps[k:]]
        length, amps = max(0.0, tx - x), rms(beyond)
        drop += per_mm * length * sum(o['mean_a'] for o in beyond)
        steps = max(1, int(length / D))
        for s in range(steps):
            put[sheet.at(x + (s + 0.5) * length / steps, y + 4.0)] += per_mm * length * amps ** 2 / steps
        watts += per_mm * length * amps ** 2
        x = tx
    return {'amps': round(rms(outputs), 1), 'watts': round(watts, 2), 'volts_lost': round(drop, 3)}


def ground_plane(thermal_sheet, ground, roles, placed, outputs):
    """The way back: from the shunts through the ground planes to the minus terminals of the left plug alone."""
    s = Sheet(thermal_sheet.nx, thermal_sheet.ny)
    s.g = [t / RHO for t in ground]
    for pad in placed[roles['j_batt'][0]].pads:
        if pad.net == 'GND':
            s.loss[s.at(*pad.center)] = 1e6

    def volts(amps):
        put = [0.0] * s.n
        for n, a in amps.items():
            pad = [q for q in placed[roles['ch'][n]['rs']].pads if q.net == 'GND'][0]
            put[s.at(pad.center[0], pad.center[1] - 1.6)] += a
        return s.solve(put, 1e-6)
    total = rms(outputs)
    mean = sum(o['mean_a'] for o in outputs)
    v = volts(dict((n, o['mean_a'] * total / mean) for n, o in enumerate(outputs, 1) if o['mean_a']))
    density = 0.0
    for k in range(s.n - s.nx):
        density = max(density, abs(s.east[k] * (v[k] - v[k + 1])) / D if k % s.nx < s.nx - 1 else 0.0, abs(s.south[k] * (v[k] - v[k + s.nx])) / D)
    watts = sum(s.east[k] * (v[k] - v[k + 1]) ** 2 for k in range(s.n - 1)) + sum(s.south[k] * (v[k] - v[k + s.nx]) ** 2 for k in range(s.n - s.nx))
    # one coil at its 6 A: how far apart are the ground of the shunt and the ground of the amplifier beside it?
    worst = 0.0
    for n in (1, 9, 18):
        v1 = volts({n: 6.0})
        pad = [q for q in placed[roles['ch'][n]['rs']].pads if q.net == 'GND'][0]
        amp = [q for q in placed[roles['ch'][n]['u']].pads if q.pin == '4'][0]
        worst = max(worst, abs(v1[s.at(pad.center[0], pad.center[1] - 1.6)] - v1[s.at(*amp.center)]))
    return {'amps': round(total, 1), 'watts': round(watts, 2), 'volts_lost': round(max(v), 3), 'amps_per_mm': round(density, 2), 'sense_error_mv': round(1000 * worst, 2), 'sense_error_a': round(worst / 0.020, 3)}


def double():
    board = layouts.build('double')
    sheet, _ = thermal(board, R.load(board))
    placed = dict((p.ref, p) for p in board.placed)
    reg = [p for p in board.placed if p.part.key == 'L78M05'][0]
    amps = 0.050 + 0.070 + 5 * 2.5e-3 + 2 * 8 * 1.4e-3 + 12 * 2e-3 + 5e-3
    watts = (BATTERY - 0.5 - 5.0) * amps + (BATTERY - 0.5) * 0.006
    put = [5.0 * amps / sheet.n] * sheet.n
    rect = box(reg, '2')
    put_in(sheet, put, rect, watts)
    rise = sheet.warm(put, sheet.side)
    cover = [0.0] * sheet.n
    spread(sheet, cover, *rect)
    here = sum(a * b for a, b in zip(rise, cover)) / sum(cover)
    del placed
    chip = ROOM + here + watts * (CASE['L78M05'][0] + under(rect))
    return {'amps': round(amps, 3), 'watts': round(watts, 2), 'board_max_c': round(ROOM + max(rise), 1), 'chip_c': round(chip, 1), 'most_c': 125.0, 'room_max_c': round(ROOM + 100.0 - chip)}


# ---------------------------------------------------------------- does the solver deserve trust?

def trials(power=1.0):
    """Two problems with known answers."""
    out = {}
    # a strip heated at one end: the book answer is a hyperbolic cosine
    s = Sheet(100, 1)
    g, h, a = 0.02, 20.0, D * 1e-3
    s.g, s.loss = [g] * 100, [h * a * a] * 100
    x = s.solve([1.0] + [0.0] * 99)
    m = math.sqrt(h / g)
    length = 100 * a
    book = math.cosh(m * (length - a / 2)) / (g * a * m * math.sinh(m * length))
    out['strip'] = {'solver': round(x[0], 1), 'book': round(book, 1)}
    # ST's own test board for the throttle bridge: 58 x 58 x 2 mm, 35 micrometres of copper on one side. The shapes are read
    # off figure 16 of DocID15701: plates beside the chip, and fans of thin tracks above and below it, counted for half.
    fans = [(21, 36.8, 37, 42, 0.5), (16, 42, 42, 48, 0.5), (11, 48, 47, 55, 0.5), (21, 16, 37, 21.2, 0.5), (16, 10, 42, 16, 0.5), (11, 3, 47, 10, 0.5)]
    plates = {16: [(1, 30, 57, 36.8, 1), (1, 36.8, 14.7, 56, 1), (43.3, 36.8, 57, 56, 1), (1, 21.8, 28, 29, 1), (30, 21.8, 57, 29, 1), (1, 11, 11.3, 21.8, 1), (46.7, 11, 57, 21.8, 1)],
              8: [(4, 30, 53, 34.9, 1), (4, 34.9, 12.5, 44, 1), (44.5, 34.9, 53, 44, 1), (10, 21.2, 28, 29, 1), (30, 21.2, 48, 29, 1)]}
    # the metal slabs inside the package, moved to whole squares so that the gap between them stays open
    slugs = {'A': (24, 30, 34, 35), 'B': (30, 24, 36, 29), 'C': (22, 24, 28, 29)}
    for area, told in ((8, {'A': 29.5, 'AB': 21.5}), (16, {'A': 26.3, 'AB': 18.8})):
        s = Sheet(58, 58, 1.0)
        cover = [0.0] * s.n
        for shape in plates[area] + fans:
            spread(s, cover, *shape)
        metal = [0.0] * s.n
        for rect in slugs.values():
            spread(s, metal, *rect)
        s.g = [K_CU * (OUTER * min(c, 1.0) + SLUG * m) + K_ALONG * 2e-3 for c, m in zip(cover, metal)]
        body = [0.0] * s.n
        spread(s, body, 19.5, 21, 38.5, 38)
        s.g = [g + K_MOULD * 2e-3 * b for g, b in zip(s.g, body)]
        put, here, there = [0.0] * s.n, [0.0] * s.n, [0.0] * s.n
        put_in(s, put, slugs['A'], power)
        x = [v / power for v in s.warm(put, 58.0)]
        spread(s, here, *slugs['A'])
        spread(s, there, *slugs['B'])
        out['st_%d_cm2' % area] = {'solver_a': round(sum(p * q for p, q in zip(x, here)) / sum(here) + 1.7, 1), 'maker_a': told['A'], 'solver_ab': round(sum(p * q for p, q in zip(x, there)) / sum(there), 1), 'maker_ab': told['AB']}
    # TI's case 7 for the LM2596S (SNVS124G, 7.4): 3 square inches of copper on top, about 16 below, 35 micrometres each
    s = Sheet(51, 51)
    cover = [1.0] * s.n
    spread(s, cover, 28.9, 28.9, 72.9, 72.9)
    metal = [0.0] * s.n
    slug = (46, 45, 56, 56)
    spread(s, metal, *slug)
    s.g = [K_CU * (OUTER * c + SLUG * m) + K_ALONG * 1.6e-3 for c, m in zip(cover, metal)]
    put, here = [0.0] * s.n, [0.0] * s.n
    put_in(s, put, slug, power)
    x = s.warm(put, 101.6)
    spread(s, here, *slug)
    through = 1.6e-3 / (K_FR4 * 44e-3 ** 2)
    out['ti_case_7'] = {'solver_a': round(sum(p * q for p, q in zip(x, here)) / sum(here) / power + 2.0 + through, 1), 'maker_a': 20.0}
    return out


def trial_errors(t):
    """Against the makers' figures: never more than 10 % too cool, and not more than 75 % too warm."""
    bad = []
    if abs(t['strip']['solver'] / t['strip']['book'] - 1) > 0.02:
        bad.append('the strip is %(solver)s, the book says %(book)s' % t['strip'])
    for k, v in t.items():
        for a, b in (('solver_a', 'maker_a'), ('solver_ab', 'maker_ab')):
            if a in v and not 0.90 <= v[a] / v[b] <= 1.75:
                bad.append('%s: %s %.1f, maker %.1f' % (k, a, v[a], v[b]))
    return bad


def limit_errors(case):
    """A chip stays 25 degrees under its maker's limit, the board under its own."""
    hot = ['the board reaches %.0f C' % case['board_max_c']] if case['board_max_c'] > BOARD_MOST else []
    return hot + ['%(what)s (%(part)s) reaches %(chip_c).0f C, the maker allows %(most_c).0f' % r for r in case['rows'] if r['chip_c'] > r['most_c'] - 25.0]


# ---------------------------------------------------------------- pages

def picture(board, sheet, rise, words):
    """One hue, pale to dark. Runs of equal squares are one rectangle."""
    ramp = ['#fdf1e7', '#fbdcc4', '#f7c19a', '#f0a26f', '#e4824a', '#cf652f', '#b04c1f', '#8b3817', '#642711', '#40180b']
    low, high = min(rise), max(rise)
    step = (high - low) / len(ramp)
    k, left, top = 4.0, 24, 62
    W, H = int(board.width * k) + 48, int(board.height * k) + 128
    o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" font-family="Segoe UI, system-ui, sans-serif" role="img" aria-labelledby="t">' % (W, H),
         '<title id="t">Calculated board temperature of COLDREAD, %.0f to %.0f C in a room at %.0f C</title>' % (ROOM + low, ROOM + high, ROOM),
         '<rect width="%d" height="%d" rx="8" fill="#ffffff"/>' % (W, H),
         '<text x="%d" y="28" font-size="19" font-weight="600" fill="#1f2328">Calculated board temperature, room at %.0f C</text>' % (left, ROOM),
         '<text x="%d" y="49" font-size="14" fill="#59636e">%s. Simulated currents, no board was measured.</text>' % (left, words)]
    for j in range(sheet.ny):
        run = None
        for i in range(sheet.nx + 1):
            v = min(int((rise[j * sheet.nx + i] - low) / step), len(ramp) - 1) if i < sheet.nx else None
            if run and run[1] != v:
                x0, x1 = run[0] * D, min(i * D, board.width)
                y1 = min((j + 1) * D, board.height)
                o.append('<rect x="%g" y="%g" width="%g" height="%g" fill="%s"/>' % (left + x0 * k, top + (board.height - y1) * k, (x1 - x0) * k + 0.4, D * k + 0.4, ramp[run[1]]))
                run = None
            if run is None and v is not None:
                run = (i, v)
    for p in board.placed:
        if p.part.key in ('IGBT', 'LM2596S', 'L78M05', 'VNH5019'):
            xs, ys = [x for q in p.pads for x, _ in q.poly], [y for q in p.pads for _, y in q.poly]
            o.append('<rect x="%g" y="%g" width="%g" height="%g" fill="none" stroke="%s" stroke-width="1.2"/>' % (left + min(xs) * k, top + (board.height - max(ys)) * k, (max(xs) - min(xs)) * k, (max(ys) - min(ys)) * k, '#ffffff' if p.part.key == 'IGBT' else '#1f2328'))
            name = {'LM2596S': '5 V regulator', 'L78M05': 'safety regulator', 'VNH5019': 'throttle bridge'}.get(p.part.key)
            if name:
                o.append('<text x="%g" y="%g" font-size="13" text-anchor="middle" fill="#1f2328" stroke="#ffffff" stroke-width="3" paint-order="stroke">%s</text>' % (left + p.cx * k, top + (board.height - min(ys)) * k + 16, name))
    o.append('<text x="%g" y="%g" font-size="13" text-anchor="middle" fill="#ffffff">the eighteen output switches</text>' % (left + board.width * k / 2, top + 58))
    o.append('<rect x="%d" y="%d" width="%g" height="%g" fill="none" stroke="#59636e"/>' % (left, top, board.width * k, board.height * k))
    y = top + board.height * k + 18
    for i, c in enumerate(ramp):
        o.append('<rect x="%g" y="%g" width="46" height="14" fill="%s"/>' % (left + 46 * i, y, c))
    for i in range(0, len(ramp) + 1, 2):
        o.append('<text x="%g" y="%g" font-size="13" text-anchor="%s" fill="#59636e">%.0f C</text>' % (left + 46 * i, y + 31, 'start' if i == 0 else 'middle', ROOM + low + step * i))
    return '\n'.join(o + ['</svg>', ''])


NAMES = {'buck': '5 V regulator', 'reg_s': 'Safety regulator'}


JOBS = [('four', 'still'), ('engine', 'still'), ('engine', 'fan'), ('engine', 'copper'), ('engine', 'plate'), ('packed', 'fan'), ('apart', 'fan'), ('packed', 'plate'), ('plug_off', 'plate')]
MUST_HOLD = [('four', 'still'), ('engine', 'fan'), ('packed', 'plate')]


def page(r):
    c, d = r['coldread'], r['double']
    runs = c['runs']
    o = ['# Heat', '', 'Written by `hardware/tools/heat.py`. **Calculated, not measured.** No board exists, and the currents come from simulated engines: full throttle, near the speed limit, for as long as it takes to get hot.', '',
         '![Calculated temperature of COLDREAD](../docs/img/heat.svg)', '', '## What this found', '']
    o += ['- ' + x for x in findings(r)]
    o += ['', '## COLDREAD', '', '| Case | Cooling | Heat | Hottest switch | Hottest spot of the board | Warmest room it allows |', '|---|---|---|---|---|---|']
    for name, how in JOBS:
        v = runs[name + '_' + how]
        o.append('| %s | %s | %.1f W | %.0f C, %.1f W | %.0f C | %s |' % (v['words'], v['cooling'], v['total_w'], v['hottest_switch']['chip_c'], v['hottest_switch']['watts'], v['board_max_c'], '%.0f C' % v['room_max_c'] if v['room_max_c'] >= ROOM else '**too hot**'))
    o += ['', 'The warmest room is the one in which every chip still stays 25 degrees under its maker\'s limit (175 C for the switches) and the board under %.0f C.' % BOARD_MOST, '', 'The parts, with the hottest engine and a fan:', '', '| Part | Heat | Board under it | Chip | Maker\'s limit |', '|---|---|---|---|---|']
    rows = runs['engine_fan']['rows']
    for what in ('coil', 'injector'):
        x = max((q for q in rows if q['what'].endswith(what)), key=lambda q: q['chip_c'])
        o.append('| Hottest %s switch | %.2f W | %.0f C | %.0f C | %.0f C |' % (what, x['watts'], x['board_c'], x['chip_c'], x['most_c']))
    for x in rows:
        if x['part'] != 'IGBT':
            name = NAMES.get(x['what'], x['what'][0].upper() + x['what'][1:])
            o.append('| %s | %.2f W | %.0f C | %.0f C | %.0f C |' % (name, x['watts'], x['board_c'], x['chip_c'], x['most_c']))
    t, g, b = c['test_transistor'], c['ground'], runs['packed_fan']['bus']
    o.append('| Test transistor, if its 20 mA never stopped | %.2f W | %.0f C | %.0f C | %.0f C |' % (t['watts'], t['board_c'], t['chip_c'], t['most_c']))
    o += ['', 'The 12 V fuse of the logic carries %.2f A here. Its maker allows 0.63 A at 70 C and 1.10 A at 23 C.' % c['supply']['i_in'], '', '## The way in and the way back', '', 'The worst wiring, everything fed through one plug, the left one. The board has two; use both.', '', '| | Current | Heat | Voltage lost |', '|---|---|---|---|',
          '| 12 V strip along the outputs | %.1f A | %.2f W | %.0f mV |' % (b['amps'], b['watts'], 1000 * b['volts_lost']),
          '| Ground planes | %.1f A | %.2f W | %.0f mV |' % (g['amps'], g['watts'], 1000 * g['volts_lost']), '',
          'The ground planes carry at most %.2f A per millimetre of width. One coil at 6 A moves the ground between a shunt and its amplifier by %.2f mV, which reads as %.0f mA.' % (g['amps_per_mm'], g['sense_error_mv'], 1000 * g['sense_error_a']), '',
          '## DOUBLE', '', 'Its only warm part is the 5 V regulator: %.2f W, %.0f C in still air, maker\'s limit %.0f C. Warmest room: %.0f C.' % (d['watts'], d['chip_c'], d['most_c'], d['room_max_c'])]
    o += ['', '## Can the sum be trusted', '', 'Problems with known answers are solved first:', '', '| Problem | Solver | Known |', '|---|---|---|', '| A strip heated at one end | %.1f K | %.1f K, from the formula |' % (r['trials']['strip']['solver'], r['trials']['strip']['book'])]
    v = r['trials']['ti_case_7']
    o.append('| TI\'s case 7 for the 5 V regulator, a whole sheet of copper below | %.1f K/W | %.1f K/W |' % (v['solver_a'], v['maker_a']))
    for k, a in (('st_8_cm2', 8), ('st_16_cm2', 16)):
        v = r['trials'][k]
        o.append('| ST\'s test board for the throttle bridge, %d cm2 of copper: chip A | %.1f K/W | %.1f K/W, read off ST\'s curve |' % (a, v['solver_a'], v['maker_a']))
        o.append('| The same: how much chip A warms chip B | %.1f K/W | %.1f K/W, read off ST\'s curve |' % (v['solver_ab'], v['maker_ab']))
    o += ['', 'TI\'s case is the one that resembles these boards, which have whole copper planes, and there the two agree. On ST\'s board, one layer of copper cut into plates and tracks, the solver comes out about half too hot. That error is on the safe side. It was not tuned away, and the allowed band of 10 % too cool to 75 % too warm was set after seeing it.']
    return '\n'.join(o + ['', '## Assumed', ''] + ['- ' + x for x in ASSUMED] + [''])


def findings(r):
    runs, e = r['coldread']['runs'], r['energy']
    still, fan, four, plate, off, row, turn = [runs[k] for k in ('engine_still', 'engine_fan', 'four_still', 'packed_plate', 'plug_off_plate', 'packed_fan', 'apart_fan')]
    h = off['hottest_switch']
    return ['**In still air COLDREAD gets too hot with a big engine held at full power**: %.0f C in the hottest switch and %.0f C in the board. A fan brings that to %.0f C and %.0f C. The hottest four-cylinder engine fits without a fan: %.0f C and %.0f C.' % (
                still['hottest_switch']['chip_c'], still['board_max_c'], fan['hottest_switch']['chip_c'], fan['board_max_c'], four['hottest_switch']['chip_c'], four['board_max_c']),
            '**Do not put the coils side by side.** With a fan, eight of the hottest coils in a row give %.0f C in the switch and %.0f C in the board. With an injector between each two it is %.0f C and %.0f C%s. A metal plate under the switches covers even the row: %.0f C and %.0f C. The plate needs an insulating pad, and it must be earthed.' % (
                row['hottest_switch']['chip_c'], row['board_max_c'], turn['hottest_switch']['chip_c'], turn['board_max_c'], ', which fits' if not limit_errors(turn) else ', still over this project\'s limits but better', plate['hottest_switch']['chip_c'], plate['board_max_c']),
            '**A plug wire that falls off would burn its switch**, whatever the cooling. The coil\'s whole energy then ends in the switch, %.1f W instead of %.1f W, and the sum gives %.0f C. The maker allows %.0f C.' % (h['watts'], plate['hottest_switch']['watts'], h['chip_c'], h['most_c']),
            '**One pulse can be too much as well.** The largest charge of a coil was %.0f mJ. The switch is rated for 180 mJ when hot and 300 mJ when cold. %d of %d coils passed the hot rating, on %d engines: they saturate near 6 A, which the ECU does not notice. With its plug in place a coil leaves only a part of that in the switch.' % (
                1000 * e['largest_pulse_j'], e['over_hot_rating'], e['coils'], e['engines_over']),
            'The ECU is frozen, so the cure for the last two belongs in the firmware of the board: a coil that passes 7 A is opened, and a full charge followed by almost no flyback, six times running, rests that output. Both are written and tested in simulation (firmware/board/src/drive.rs), and neither has met a real coil. Until one has, never run a coil without its plug.']


def calculate():
    engines = load_engines()
    runs, heat, other = {}, None, None
    with multiprocessing.Pool(min(4, os.cpu_count() or 1)) as pool:
        for name, how, v, rise in pool.imap_unordered(work, [('rest', None)] + JOBS):
            if name == 'rest':
                other = v
            else:
                runs[name + '_' + how] = v
                heat = rise if (name, how) == ('engine', 'still') else heat
    coils = [(o, e['seed']) for e in engines for o in e['outputs'] if o['load'] == 'coil' and o['opens']]
    over = [seed for o, seed in coils if o['pulse_j'] > 0.180]
    sink, near = 0.020 * BATTERY, runs['engine_fan']['board_mean_c']
    return {'command': 'python3 hardware/tools/heat.py', 'calculated_not_measured': True, 'engines': len(engines), 'room_c': ROOM, 'trials': other['trials'], 'double': other['double'],
            'energy': {'largest_pulse_j': max(o['pulse_j'] for o, _ in coils), 'coils': len(coils), 'over_hot_rating': len(over), 'engines_over': len(set(over))},
            'coldread': {'runs': runs, 'ground': other['ground'], 'supply': dict((k, round(v, 3)) for k, v in supplies(BATTERY).items()),
                         'test_transistor': {'watts': round(sink, 2), 'board_c': near, 'chip_c': round(near + sink * SMALL['FMMT459'][0], 1), 'most_c': SMALL['FMMT459'][1]}}}, heat


def differs(a, b, where=''):
    """Where two results differ by more than the last digits that another machine may round another way."""
    if isinstance(a, dict) and isinstance(b, dict) and sorted(a) == sorted(b):
        return [x for k in a for x in differs(a[k], b[k], where + '.' + k)]
    if isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        return [x for k, (p, q) in enumerate(zip(a, b)) for x in differs(p, q, '%s.%d' % (where, k))]
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return [] if abs(a - b) <= max(0.3, 0.005 * abs(a)) else ['%s: stored %s, now %s' % (where[1:], b, a)]
    return [] if a == b else ['%s changed' % where[1:]]


def main():
    r, rise = calculate()
    bad = trial_errors(r['trials'])
    runs = r['coldread']['runs']
    for name, how in MUST_HOLD:
        bad += ['%s, %s: %s' % (name, how, x) for x in limit_errors(runs[name + '_' + how])]
    if r['double']['chip_c'] > r['double']['most_c'] - 25.0:
        bad.append('the regulator of DOUBLE reaches %.0f C' % r['double']['chip_c'])
    if not limit_errors(runs['engine_still']):      # the limits can fail, and here they do
        bad.append('the hottest engine in still air went unnoticed')
    if '--check' in sys.argv:
        with open(RESULT, encoding='utf-8') as fh:
            stored = json.load(fh)
        bad += differs(r, stored)
        with open(PAGE, encoding='utf-8') as fh:
            if fh.read() != page(stored):
                bad.append('hardware/HEAT.md does not match docs/results/heat.json')
    else:
        board = layouts.build('coldread')
        sheet = Sheet(int(math.ceil(board.width / D)), int(math.ceil(board.height / D)))
        for path, text in ((RESULT, json.dumps(r, indent=1, sort_keys=True) + '\n'), (PAGE, page(r)), (PICTURE, picture(board, sheet, rise, 'Hottest engine, full power, still air'))):
            with open(path, 'w', encoding='utf-8', newline='\n') as fh:
                fh.write(text)
    for name, how in JOBS:
        v = runs[name + '_' + how]
        print('%-9s %-7s %5.1f W   board %4.0f C   hottest switch %4.0f C   %s' % (name, how, v['total_w'], v['board_max_c'], v['hottest_switch']['chip_c'], 'fits' if not limit_errors(v) else 'too hot'))
    print('double    still   %5.2f W in the regulator, %.0f C' % (r['double']['watts'], r['double']['chip_c']))
    for line in bad:
        print('PROBLEM   ' + line)
    print('heat: ' + ('the three cases that must hold do' if not bad else '%d PROBLEM(S)' % len(bad)))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
