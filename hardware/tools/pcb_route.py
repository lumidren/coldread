# -*- coding: utf-8 -*-
"""A small grid router for the COLDREAD boards.

It routes the netlist of a board between its placed pads. Signals run on the two
outer layers. The inner layers are solid planes, one net each.

Signals are routed with A* on a 0.2 mm grid, eight directions, with a penalty
for each turn so that tracks come out as long straight runs and 45 degree
bends. Supply nets are routed wide and neck down at pins.

Plane nets: every surface pad of a plane net gets a short stub and a via
(fanout); a through-hole pad reaches its plane through its own barrel. A pad
that found no room for a via is joined by a track to copper of its net that
does reach the plane. Afterwards both outer layers are flooded with ground,
keeping clearance, and islands that touch no ground copper are dropped.

pcb_check.py does not trust any of this: it rebuilds the copper, cuts the
antipads out of both inner planes and proves the connections from the result.

The router started in earlier board projects of mine and was adapted here.
"""
import array
import ctypes
import math
import os

G = 0.2                 # grid pitch, mm (the same grid as pcb_model.G)
CLEAR = 1               # clearance in cells (0.2 mm) around copper of another net
VIA_R = 1               # via copper radius in cells (0.6 mm pad)
VIA_COST = float(os.environ.get('COLDREAD_VIA', 6.0))
HV_CLEAR = 5            # clearance in cells (1.0 mm) around copper of a high-voltage net
BLOCK = 65535
SHARED = 65534

TOLL = float(os.environ.get('COLDREAD_TOLL', 60.0))             # what one cell of another net's track costs the ripping search
HIST = float(os.environ.get('COLDREAD_HIST', 25.0))             # what a cell's price rises by each time a track is pushed off it

HOLES = 0.25             # mm between the walls of two holes
VIA_RING = [(di, dj) for dj in range(-2, 3) for di in range(-2, 3) if (di or dj) and math.hypot(di, dj) * G < 0.3 + HOLES]
DIRS = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)]


class Job(ctypes.Structure):
    """The argument of search() in route_kernel.rs, field for field."""
    _fields_ = [('w', ctypes.c_int32), ('h', ctypes.c_int32), ('net', ctypes.c_uint16), ('side', ctypes.c_uint8), ('rip', ctypes.c_uint8),
                ('via_r', ctypes.c_int32), ('wide', ctypes.c_int32), ('limit', ctypes.c_int32),
                ('via_cost', ctypes.c_double), ('weight', ctypes.c_double), ('toll', ctypes.c_double), ('gx', ctypes.c_double), ('gy', ctypes.c_double),
                ('sx', ctypes.c_double), ('sy', ctypes.c_double), ('neck', ctypes.c_double),
                ('own', ctypes.c_void_p * 4), ('keep', ctypes.c_void_p * 4), ('base_own', ctypes.c_void_p * 4), ('base_keep', ctypes.c_void_p * 4),
                ('zone', ctypes.c_void_p), ('smd', ctypes.c_void_p), ('drill', ctypes.c_void_p), ('hist', ctypes.c_void_p), ('tree', ctypes.c_void_p),
                ('starts', ctypes.c_void_p), ('n_starts', ctypes.c_int32), ('layers', ctypes.c_int32)]


def cells_of(n):
    """One 16-bit net number per grid cell."""
    return array.array('H', bytes(2 * n))


def kernel(_loaded=[]):
    """route_kernel.rs as a loaded library, compiled with plain rustc into the temp folder when its source has changed."""
    if not _loaded:
        import hashlib
        import os
        import subprocess
        import tempfile
        source = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'route_kernel.rs')
        with open(source, 'rb') as handle:
            tag = hashlib.sha256(handle.read()).hexdigest()[:16]
        path = os.path.join(tempfile.gettempdir(), 'coldread-route-kernel-%s.%s' % (tag, 'dll' if os.name == 'nt' else 'so'))
        if not os.path.exists(path):
            subprocess.check_call(['rustc', '--edition', '2021', '-O', '--crate-type', 'cdylib', '--crate-name', 'route_kernel', '-o', path, source])
        lib = ctypes.CDLL(path)
        lib.search.restype = ctypes.c_int32
        lib.search.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        lib.mark.restype = None
        lib.mark.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_int32, ctypes.c_int32, ctypes.c_void_p, ctypes.c_int32,
                             ctypes.c_uint16, ctypes.c_int32, ctypes.c_uint16, ctypes.c_uint16]
        _loaded.append(lib)
    return _loaded[0]


class Route(object):
    def __init__(self, board, planes):
        self.board = board
        self.planes = set(planes)
        self.W = int(round(board.width / G)) + 1
        self.H = int(round(board.height / G)) + 1
        self.N = self.W * self.H
        self.sheets = tuple(range(board.sheets))            # layers that carry tracks: 0 top, 1 bottom, 2 and 3 inside
        self.own = [cells_of(self.N) for _ in self.sheets]
        self.keep = [cells_of(self.N) for _ in self.sheets]
        self.net_id, self.net_name = {}, {}
        # the isolated zone: cells inside it carry only isolated nets, cells outside only the others
        self.zone = bytearray(board.zone()[2])
        self.isonet = bytearray(65536)
        self.hv = set(board.hv)
        self.wide = dict(board.wide)
        self.tracks = []        # (layer, [(x, y)], width_mm, net)
        self.vias = []          # (x, y, net)
        self.failed = []
        self.connections = 0
        self.routed = 0
        self.pours = {}             # net -> {layer: rects}
        self.pour_mask = {}         # (net, layer) -> cell mask
        self.fanout_missed = []
        self.also = []              # vias that a connection shares with another of its net
        self.journal = None         # what was marked since snapshot(), so that a net can be taken back
        self.links = {}
        self.hist = array.array('f', bytes(4 * len(self.sheets) * self.N))
        self.smd = bytearray(self.N)    # cells of small surface pads: no via may sit in them

    # ---------------------------------------------------------- cells
    def cell(self, x, y):
        i = int(round(x / G))
        j = int(round(y / G))
        return min(max(i, 0), self.W - 1), min(max(j, 0), self.H - 1)

    def idx(self, i, j):
        return j * self.W + i

    def nid(self, net):
        if net not in self.net_id:
            k = len(self.net_id) + 1
            self.net_id[net], self.net_name[k] = k, net
            self.isonet[k] = self.board.domain(net)
        return self.net_id[net]

    def poly_cells(self, poly, grow=0.0):
        xs, ys = [p[0] for p in poly], [p[1] for p in poly]
        i0, j0 = self.cell(min(xs) - grow, min(ys) - grow)
        i1, j1 = self.cell(max(xs) + grow, max(ys) + grow)
        out = []
        for j in range(j0, j1 + 1):
            for i in range(i0, i1 + 1):
                x, y = i * G, j * G
                if inside(poly, x, y) or (grow and near_poly(poly, x, y, grow)):
                    out.append(self.idx(i, j))
        if not out:
            cx, cy = sum(xs) / len(xs), sum(ys) / len(ys)
            i, j = self.cell(cx, cy)
            out.append(self.idx(i, j))
        return out

    def mark(self, layer, cells, n, clear=None):
        own, keep, W = self.own[layer], self.keep[layer], self.W
        if clear is None:
            clear = HV_CLEAR if self.net_name.get(n) in self.hv else CLEAR
        if not isinstance(cells, array.array):
            cells = array.array('i', cells)
        if self.journal is not None:
            self.journal.append((layer, cells, n))
        kernel().mark((ctypes.c_uint16 * self.N).from_buffer(own), (ctypes.c_uint16 * self.N).from_buffer(keep), W, self.H,
                      cells.buffer_info()[0], len(cells), n, clear, BLOCK, SHARED)

    def block(self, layer, cells):
        for c in cells:
            self.own[layer][c] = BLOCK
            self.keep[layer][c] = BLOCK

    def ok(self, n, layer, c):
        o = self.own[layer][c]
        if o == n:
            return True
        if o:
            return False
        if self.zone[c] != self.isonet[n]:
            return False
        k = self.keep[layer][c]
        return k == 0 or k == n

    def ok_wide(self, n, layer, c, r):
        W = self.W
        i, j = c % W, c // W
        if i < r or j < r or i >= W - r or j >= self.H - r:
            return False
        own, keep, zone, side = self.own[layer], self.keep[layer], self.zone, self.isonet[n]
        for dj in range(-r, r + 1):
            base = (j + dj) * W + i
            for di in range(-r, r + 1):
                k = base + di
                o = own[k]
                if o == n:
                    continue
                if o or zone[k] != side:
                    return False
                v = keep[k]
                if v and v != n:
                    return False
        return True

    def disk(self, c, r):
        W = self.W
        i, j = c % W, c // W
        out = []
        for dj in range(-r, r + 1):
            for di in range(-r, r + 1):
                if di * di + dj * dj <= r * r + r + 1 and 0 <= i + di < W and 0 <= j + dj < self.H:
                    out.append((j + dj) * W + i + di)
        return out

    # ---------------------------------------------------------- setup
    def prepare(self):
        b = self.board
        edge = 0.5
        for j in range(self.H):
            for i in range(self.W):
                x, y = i * G, j * G
                if 3.2 < x < b.width - 3.2 and 3.2 < y < b.height - 3.2:
                    continue
                if x < edge or y < edge or x > b.width - edge or y > b.height - edge or not inside(b.outline, x, y) or \
                        dist_to_poly(b.outline, x, y) < edge:
                    c = self.idx(i, j)
                    for layer in self.sheets:
                        self.own[layer][c] = BLOCK
                        self.keep[layer][c] = BLOCK
        for hx, hy, r in b.holes:
            cells = self.poly_cells(ring_poly(hx, hy, r + 1.5))
            for layer in self.sheets:
                self.block(layer, cells)
        for fx, fy in b.fiducials:              # nothing may show in the opening round a fiducial
            self.block(0, self.poly_cells(ring_poly(fx, fy, 1.35)))
        for slot in b.slots:
            cells = self.poly_cells(slot, grow=0.45)
            for layer in self.sheets:
                self.block(layer, cells)
        for x0, y0, x1, y1 in b.route_keepouts:
            cells = self.poly_cells([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
            for layer in self.sheets:
                self.block(layer, cells)
        for x0, y0, x1, y1 in b.keepouts_top:
            x0, y0, x1, y1 = x0 - 0.15, y0 - 0.15, x1 + 0.15, y1 + 0.15
            self.block(0, self.poly_cells([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]))
        self.pad_cells = {}
        for pad in b.pads():
            n = self.nid(pad.net) if pad.net else SHARED - 1
            cells = self.poly_cells(pad.poly, grow=0.1)     # a pad edge is never more than 0.1 mm past its cells
            self.pad_cells[id(pad)] = cells
            if not pad.th and len(cells) * G * G <= 10.0:
                for c in cells:
                    self.smd[c] = 1
            layers = self.sheets if pad.th else (0,)
            for layer in layers:
                self.mark(layer, cells, n)

        self.narrow()

    def narrow(self):
        """A track may not leave a fine-pitch pad along its edge: cells of a pad that are less than 0.3 mm from a pad of
        another net (a track there would be closer than 0.2 mm) are closed, and only the middle of the pad stays open."""
        buckets = {}
        for pad in self.board.pads():
            buckets.setdefault((int(pad.center[0] // 3), int(pad.center[1] // 3)), []).append(pad)
        for pad in self.board.pads():
            xs, ys = [q[0] for q in pad.poly], [q[1] for q in pad.poly]
            if pad.th or min(max(xs) - min(xs), max(ys) - min(ys)) > 0.7:
                continue
            bx, by = int(pad.center[0] // 3), int(pad.center[1] // 3)
            near = [q for dx in (-1, 0, 1) for dy in (-1, 0, 1) for q in buckets.get((bx + dx, by + dy), ())
                    if q is not pad and q.net != pad.net and abs(q.center[0] - pad.center[0]) < 3 and abs(q.center[1] - pad.center[1]) < 3]
            keep, shut = [], []
            for c in self.pad_cells[id(pad)]:
                x, y = (c % self.W) * G, (c // self.W) * G
                (shut if any(inside(q.poly, x, y) or dist_to_poly(q.poly, x, y) < 0.3 - 1e-6 for q in near) else keep).append(c)
            if keep and shut:
                self.pad_cells[id(pad)] = keep
                for c in shut:
                    self.own[0][c] = SHARED - 1

    # ---------------------------------------------------------- planes
    def fanout(self):
        """A via beside every surface pad of a plane net.

        Pads that a hand-drawn track already joins to each other share one via: the pads of small parts
        are served first, and a pad that by then reaches its plane through the drawn track is done."""
        drawn = set(id(p) for net in self.planes for p in self.pre.get(net, (None, []))[1])
        count = {}
        for pad in self.board.pads():
            count[pad.ref] = count.get(pad.ref, 0) + 1
        pads = sorted(self.board.pads(), key=lambda p: 1 if (id(p) in drawn and count[p.ref] > 2) else 0)
        for pad in pads:
            if pad.net not in self.planes or pad.th:
                continue
            n = self.nid(pad.net)
            self.connections += 1
            if id(pad) in drawn and self.pad_cells[id(pad)][0] in self.plane_tree(pad.net):
                self.routed += 1
                continue
            cells = self.pad_cells[id(pad)]
            area = len(cells) * G * G
            px, py = pad.center
            if area > 10.0:
                # an exposed pad or a large ground pad: vias inside it
                xs, ys = [p[0] for p in pad.poly], [p[1] for p in pad.poly]
                w, h = max(xs) - min(xs), max(ys) - min(ys)
                nx, ny = max(1, int(w / 2.2)), max(1, int(h / 2.2))
                for a in range(nx):
                    for bb in range(ny):
                        vx = min(xs) + w * (a + 0.5) / nx
                        vy = min(ys) + h * (bb + 0.5) / ny
                        self.place_via(n, *self.cell(vx, vy), force=True)
                self.routed += 1
                continue
            best = self.via_spot(n, pad)
            if best is None:
                self.fanout_missed.append(pad)
                self.connections -= 1           # join_plane() counts it when it joins the pad by a track
                continue
            (i, j), path = best
            self.place_via(n, i, j)
            self.commit(n, 0, path, 0)
            self.routed += 1

    def via_spot(self, n, pad):
        px, py = pad.center
        ci, cj = self.cell(px, py)
        best, holes = None, self.drilled(n)
        for r in range(2, 27):
            ring_cells = []
            for dj in range(-r, r + 1):
                for di in range(-r, r + 1):
                    if max(abs(di), abs(dj)) != r:
                        continue
                    ring_cells.append((di * di + dj * dj, ci + di, cj + dj))
            ring_cells.sort()
            for _, i, j in ring_cells:
                if not (0 < i < self.W - 1 and 0 < j < self.H - 1):
                    continue
                c = self.idx(i, j)
                if self.on_smd(c) or holes[c] == 1 or not all(self.ok_wide(n, k, c, VIA_R) for k in self.sheets):
                    continue
                path = self.straight(n, 0, ci, cj, i, j)
                if path is not None:
                    return (i, j), path
        return best

    def on_smd(self, c):
        """True when a via at this cell would overlap a small surface pad (solder would wick into it)."""
        smd, W = self.smd, self.W
        return smd[c] or smd[c - 1] or smd[c + 1] or smd[c - W] or smd[c + W] or smd[c - W - 1] or smd[c - W + 1] or smd[c + W - 1] or smd[c + W + 1]

    def straight(self, n, layer, i0, j0, i1, j1):
        steps = max(abs(i1 - i0), abs(j1 - j0))
        path = []
        for s in range(steps + 1):
            i = i0 + int(round((i1 - i0) * s / float(steps or 1)))
            j = j0 + int(round((j1 - j0) * s / float(steps or 1)))
            c = self.idx(i, j)
            if not self.ok(n, layer, c):
                return None
            path.append((layer, i, j))
        return path

    def drilled(self, n):
        """Cells where a via of net n may not go because a hole of the same net is less than 0.25 mm away: 1. An existing via itself: 2.
        Holes of other nets are kept away by the clearance of their copper."""
        mask, W = bytearray(self.N), self.W
        net = self.net_name[n]
        if not hasattr(self, 'barrels'):
            self.barrels = {}
            for p in self.board.pads():
                if p.th:
                    self.barrels.setdefault(p.net, []).append((self.idx(*self.cell(*p.center)), (p.drill or 0.8) / 2.0))
        for c, r in self.barrels.get(net, ()):
            k = int((r + 0.15 + HOLES) / G)
            for dj in range(-k, k + 1):
                for di in range(-k, k + 1):
                    if 0 <= c + dj * W + di < self.N and math.hypot(di, dj) * G < r + 0.15 + HOLES:
                        mask[c + dj * W + di] = 1
        for x, y, other in self.vias:
            if other == net:
                c = self.idx(*self.cell(x, y))
                for d in VIA_RING:
                    k = c + d[1] * W + d[0]
                    if 0 <= k < self.N and not mask[k]:
                        mask[k] = 1
        for x, y, other in self.vias:
            if other == net:
                mask[self.idx(*self.cell(x, y))] = 2
        return mask

    def place_via(self, n, i, j, force=False):
        c = self.idx(i, j)
        cells_at = self.disk(c, VIA_R)
        if any(v[2] == self.net_name[n] and abs(v[0] - i * G) < 1e-6 and abs(v[1] - j * G) < 1e-6 for v in self.vias):
            if self.journal is not None:        # shared with another connection: this one must keep it if that one goes
                self.also.append((i * G, j * G, self.net_name[n]))
                for layer in self.sheets:
                    self.mark(layer, cells_at, n)
            return
        cells = self.disk(c, VIA_R)
        for layer in self.sheets:
            self.mark(layer, cells, n)
        self.vias.append((i * G, j * G, self.net_name[n]))

    # ---------------------------------------------------------- tracks laid by hand
    def preroute(self):
        """Lays down the tracks that boards.py draws by hand, before anything is searched for.

        board.preroutes is a list of (net, pads, points): points are (layer, x, y) in millimetres on the grid,
        joined by horizontal, vertical or 45 degree runs; the same place on the other layer is a via. pads is a
        list of (ref, pin, end): that pad is joined to the first (end 0) or last (end -1) point, which must lie
        on it. Each cell is checked against the clearance rules as it is laid; a clash is an error in the drawing."""
        self.pre = {}
        self.pre_lines = {}         # net -> the centre lines drawn for it, each a set of cells
        self.escape = {}
        drawn = [(item, False) for item in getattr(self.board, 'preroutes', ())] + [(item, True) for item in getattr(self.board, 'escapes', ())]
        for item, is_escape in drawn:
            net, pads, points = item[:3]
            width = item[3] if len(item) > 3 else 0             # half width in steps: 0 is 0.2 mm, 1 is 0.6, 2 is 1.0 ...
            n = self.nid(net)
            path = []
            for layer, x, y in points:
                i, j = int(round(x / G)), int(round(y / G))
                if not path:
                    path.append((layer, i, j))
                    continue
                pl, pi, pj = path[-1]
                if layer != pl:
                    if (i, j) != (pi, pj):
                        raise ValueError('preroute of %s changes layer away from where it stands' % net)
                    path.append((layer, i, j))
                    continue
                di, dj = i - pi, j - pj
                steps = max(abs(di), abs(dj))
                if steps and not (abs(di) in (0, steps) and abs(dj) in (0, steps)):
                    raise ValueError('preroute of %s bends at an angle that is not a multiple of 45 degrees' % net)
                for k in range(1, steps + 1):
                    path.append((layer, pi + di // steps * k, pj + dj // steps * k))
            for k, (layer, i, j) in enumerate(path):
                c = self.idx(i, j)
                via = (k > 0 and path[k - 1][0] != layer) or (k + 1 < len(path) and path[k + 1][0] != layer)
                cells = self.disk(c, VIA_R) if via else [c]
                for lay in (self.sheets if via else (layer,)):
                    for cc in cells:
                        if not self.ok(n, lay, cc):
                            raise ValueError('preroute of %s is not clear at (%.1f, %.1f) on layer %d: %s is there' % (
                                net, i * G, j * G, lay, self.net_name.get(self.own[lay][cc]) or self.net_name.get(self.keep[lay][cc]) or 'an edge or two nets'))
            self.commit(n, None, path, width)
            if is_escape:
                # a way out for one pad: the search for this pad may start anywhere along it
                ref, pin, end = pads[0]
                pad = self.board.pad(ref, pin)
                if self.idx(path[0][1], path[0][2]) not in self.pad_cells[id(pad)]:
                    raise ValueError('escape of %s does not start on %s.%s' % (net, ref, pin))
                self.stub(n, pad, path[0])
                self.escape.setdefault(id(pad), set()).update(layer * self.N + self.idx(i, j) for layer, i, j in path)
                continue
            cells, done = self.pre.setdefault(net, (set(), []))
            self.pre_lines.setdefault(net, []).append(set(layer * self.N + self.idx(i, j) for layer, i, j in path))
            for layer, i, j in path:
                cells.add(layer * self.N + self.idx(i, j))
            for ref, pin, end in pads:
                pad = self.board.pad(ref, pin)
                node = path[0] if end == 0 else path[-1]
                if self.idx(node[1], node[2]) not in self.pad_cells[id(pad)]:
                    raise ValueError('preroute of %s does not end on %s.%s' % (net, ref, pin))
                self.stub(n, pad, node)
                if pad not in done:
                    done.append(pad)

    def auto_escapes(self, beyond=1.0):
        """A short straight track out of every signal pin of every part with five pads or more, laid before any
        net is searched for. Without it a neighbour's track can close the only way out of a fine-pitch pin, and
        this router never takes a track back. The search for that pin may then start anywhere along its stub."""
        drawn = set(id(p) for cells, pads in self.pre.values() for p in pads) | set(self.escape)
        W = self.W
        for part in self.board.placed:
            if len(part.pads) < 5:
                continue
            mx = sum(p.center[0] for p in part.pads) / len(part.pads)
            my = sum(p.center[1] for p in part.pads) / len(part.pads)
            for pad in part.pads:
                if pad.th or not pad.net or pad.net in self.planes or id(pad) in drawn:
                    continue
                n = self.nid(pad.net)
                xs, ys = [q[0] for q in pad.poly], [q[1] for q in pad.poly]
                w, h = max(xs) - min(xs), max(ys) - min(ys)
                dx, dy = pad.center[0] - mx, pad.center[1] - my
                if abs(w - h) < 0.05:
                    across = abs(dx) > abs(dy)
                else:
                    across = w > h
                if across:
                    di, dj = (1 if dx > 0 else -1), 0
                    reach = w / 2.0 + beyond
                else:
                    di, dj = 0, (1 if dy > 0 else -1)
                    reach = h / 2.0 + beyond
                i, j = self.cell(*pad.center)
                if self.idx(i, j) not in self.pad_cells[id(pad)]:
                    continue
                path, own_cells = [(0, i, j)], set(self.pad_cells[id(pad)])
                for step in range(1, int(round(reach / G)) + 1):
                    ii, jj = i + di * step, j + dj * step
                    if not (0 < ii < W - 1 and 0 < jj < self.H - 1) or not self.ok(n, 0, self.idx(ii, jj)):
                        break
                    path.append((0, ii, jj))
                outside = [p for p in path if self.idx(p[1], p[2]) not in own_cells]
                if len(outside) < 3:
                    continue
                self.commit(n, None, path, 0)
                self.stub(n, pad, path[0])
                self.escape.setdefault(id(pad), set()).update(layer * self.N + self.idx(a, b) for layer, a, b in path)

    def trim(self):
        """Shortens every thin signal track to the last point that something else of its net shares, and drops what nothing uses:
        escapes that were laid in case, and ends left behind by a connection that was taken back."""
        pads = {}
        for p in self.board.pads():
            if p.net:
                pads.setdefault(p.net, []).append(p)
        vias = {}
        for x, y, net in self.vias:
            vias.setdefault(net, set()).add(self.cell(x, y))

        def line(pts):
            out = []
            for a, b in zip(pts, pts[1:]):
                (i0, j0), (i1, j1) = self.cell(*a), self.cell(*b)
                steps = max(abs(i1 - i0), abs(j1 - j0)) or 1
                out += [(i0 + (i1 - i0) * q // steps, j0 + (j1 - j0) * q // steps) for q in range(steps + 1)]
            return [c for k, c in enumerate(out) if not k or c != out[k - 1]]
        by_net = {}
        for k, t in enumerate(self.tracks):
            by_net.setdefault(t[3], []).append(k)
        drop = set()
        for net, some in by_net.items():
            if net in self.planes or net in self.hv:
                continue
            on_pad = {0: set(), 1: set()}
            for p in pads.get(net, ()):
                for c in self.poly_cells(p.poly, grow=0.02):
                    on_pad[0].add((c % self.W, c // self.W))
                    if p.th:
                        on_pad[1].add((c % self.W, c // self.W))
            lines = dict((k, line(self.tracks[k][1])) for k in some)
            changed = True
            while changed:
                changed = False
                count = {}
                for k, cells in lines.items():
                    for c in set(cells):
                        count[(self.tracks[k][0], c)] = count.get((self.tracks[k][0], c), 0) + 1
                for k in list(lines):
                    layer, pts, width, _net = self.tracks[k]
                    if width > 0.3:
                        continue
                    cells = lines[k]
                    held = [q for q, c in enumerate(cells) if count[(layer, c)] > 1 or c in vias.get(net, ()) or c in on_pad[0 if layer == 0 else 1]]
                    if not held or (len(held) == 1 and len(cells) > 1) or held[0] == held[-1]:
                        if len(cells) > 1:
                            del lines[k]
                            drop.add(k)
                            changed = True
                            break
                        continue
                    lo, hi = held[0], held[-1]
                    if lo == 0 and hi == len(cells) - 1:
                        continue
                    lines[k] = cells[lo:hi + 1]
                    grid = [(i * G, j * G) for i, j in lines[k]]
                    first = [pts[0]] if lo == 0 else [grid[0]]
                    last = [pts[-1]] if hi == len(cells) - 1 else [grid[-1]]
                    inner = [q for q in pts[1:-1] if self.cell(*q) in set(lines[k][1:-1])]
                    self.tracks[k] = (layer, first + inner + last, width, net)
                    changed = True
                    break
        self.tracks = [t for k, t in enumerate(self.tracks) if k not in drop]
        # a via that nothing uses on a second layer is only a hole
        meets = {}
        for layer, pts, _w, net in self.tracks:
            for c in line(pts):
                meets.setdefault((net, c), set()).add(layer)
        for net, some in pads.items():
            for p in some:
                for c in self.poly_cells(p.poly, grow=0.02):
                    meets.setdefault((net, (c % self.W, c // self.W)), set()).add(0)
        before = len(self.vias)
        self.vias = [v for v in self.vias if v[2] in self.planes or v in self.drawn_rows or len(meets.get((v[2], self.cell(v[0], v[1])), ())) > 1]
        return before - len(self.vias)

    # ---------------------------------------------------------- signals
    def route_all(self, first=(), only=None, skip=()):
        """first: nets to route before the others, the ones an earlier attempt could not finish."""
        nets = {}
        for pad in self.board.pads():
            if pad.net and pad.net not in self.planes and pad.net not in skip and (only is None or pad.net in only):
                nets.setdefault(pad.net, []).append(pad)
        rank = dict((net, i) for i, net in enumerate(first))
        order = sorted(nets.items(), key=lambda kv: (rank.get(kv[0], len(rank)), -self.wide.get(kv[0], 0), mst_length(kv[1])))
        import time
        started, done = time.time(), 0
        for net, pads in order:
            if len(pads) < 2:
                continue
            t0 = time.time()
            self.route_net(net, pads)
            done += 1
            if getattr(self, 'log', None) and (time.time() - t0 > 4.0 or done % 10 == 0):
                self.log('    %3d of %d nets, %4.0f s  (%s: %d pads, %.1f s)' % (done, len(order), time.time() - started, net, len(pads), time.time() - t0))

    def route_net(self, net, pads):
        n = self.nid(net)
        r = self.wide.get(net, 0)
        pre = getattr(self, 'pre', {}).get(net)
        if pre and pre[1]:
            # part of this net is already laid by hand: start from that copper and the pads it joins
            tree_pads = [p for p in pads if p in pre[1]]
            tree = set(pre[0])
            for p in tree_pads:
                for c in self.pad_cells[id(p)]:
                    tree.add(c)
                    if p.th:
                        tree.update(k * self.N + c for k in self.sheets[1:])
            self.connections += len(tree_pads) - 1
            self.routed += len(tree_pads) - 1
            rest = [p for p in pads if p not in tree_pads]
        else:
            tree_pads = [pads[0]]
            tree = set()
            for c in self.pad_cells[id(pads[0])]:
                tree.add(c)
                if pads[0].th:
                    tree.update(k * self.N + c for k in self.sheets[1:])
            rest = pads[1:]
        escape = getattr(self, 'escape', {})
        for p in tree_pads:
            tree.update(escape.get(id(p), ()))
        while rest:
            # the pad nearest to the tree goes next
            rest.sort(key=lambda p: min((p.center[0] - q.center[0]) ** 2 + (p.center[1] - q.center[1]) ** 2 for q in tree_pads))
            pad = rest.pop(0)
            self.connections += 1
            target = min(tree_pads, key=lambda q: (pad.center[0] - q.center[0]) ** 2 + (pad.center[1] - q.center[1]) ** 2)
            out = escape.get(id(pad), ())
            path, width_r = (self.astar(n, pad, tree, target.center, r, limit=120000, starts=out), r) if r else (self.astar(n, pad, tree, target.center, 0, starts=out), 0)
            if path is None and r:
                path, width_r = self.astar(n, pad, tree, target.center, 0, starts=out), r      # commit() necks it down where the width is not clear
            if path is None:
                # left out of the tree: a later pad that reached it would only be joined to this one
                self.failed.append((pad.ref, pad.pin, net))
                if getattr(self, 'log', None):
                    self.log('    open: %s.%s %s' % (pad.ref, pad.pin, net))
                continue
            mark_at = self.begin()
            self.commit(n, None, path, width_r)
            # A path starts and ends on a grid cell inside a pad. On a fine-pitch pad that cell can sit
            # a few hundredths of a millimetre inside the copper, so each end gets a stub to the pad centre.
            if self.idx(path[0][1], path[0][2]) in self.pad_cells[id(pad)]:
                self.stub(n, pad, path[0])
            end_layer, ei, ej = path[-1]
            end_cell = self.idx(ei, ej)
            for q in tree_pads:
                if end_cell in self.pad_cells[id(q)] and (q.th or end_layer == 0):
                    self.stub(n, q, path[-1])
                    break
            self.end(n, mark_at, path)
            for layer, i, j in path:
                tree.add(layer * self.N + self.idx(i, j))
            for c in self.pad_cells[id(pad)]:
                tree.add(c)
                if pad.th:
                    tree.update(k * self.N + c for k in self.sheets[1:])
            tree.update(out)
            tree_pads.append(pad)
            self.routed += 1

    # ---------------------------------------------------------- taking tracks back
    def snapshot(self):
        """Everything laid so far (pads, plane vias, hand-drawn tracks, escapes) is fixed; everything after it can be taken back,
        one connection at a time."""
        self.base_own = [a[:] for a in self.own]
        self.base_keep = [a[:] for a in self.keep]
        self.base_tracks, self.base_vias = list(self.tracks), list(self.vias)
        self.journal = []
        self.hist = array.array('f', bytes(4 * len(self.sheets) * self.N))
        self.links = {}                         # number -> (net, tracks, vias, marks, the cells of its centre line)
        self.next_link = 0
        self.over = {}                          # layer * N + cell -> numbers of the connections whose copper is there

    def begin(self):
        self.also = []
        return len(self.tracks), len(self.vias), len(self.journal or ())

    def end(self, n, at, path):
        """What was laid since begin() is one connection: remember it as such."""
        if self.journal is None:
            return
        t, v, m = at
        self.links[self.next_link] = (n, self.tracks[t:], self.vias[v:] + self.also, self.journal[m:], set(k * self.N + self.idx(i, j) for k, i, j in path))
        for layer, cells, _n in self.journal[m:]:
            off = layer * self.N
            for c in cells:
                self.over.setdefault(off + c, set()).add(self.next_link)
        self.next_link += 1

    def take_back(self, numbers, path=(), by=0):
        """Removes connections. The cells they were in the way at get dearer, so that two nets do not push each other out for ever."""
        for layer, i, j in path:
            c = self.idx(i, j)
            if not self.ok(by, layer, c):
                self.hist[layer * self.N + c] += HIST
        nets, gone = set(), set()
        W, N = self.W, self.N
        for k in numbers:
            n, _t, _v, marks, _p = self.links.pop(k)
            nets.add(n)
            for layer, cells, _n in marks:
                off = layer * N
                for c in cells:
                    gone.add(off + c)
                    here = self.over.get(off + c)
                    if here:
                        here.discard(k)
                        if not here:
                            del self.over[off + c]
        if not gone:
            return nets
        # Only the cells round what was removed change: put them back to the fixed state, then mark again the connections that reach them.
        ring = [dj * W + di for dj in range(-CLEAR, CLEAR + 1) for di in range(-CLEAR, CLEAR + 1)]
        area = set(q + d for q in gone for d in ring)
        for q in area:
            layer, c = divmod(q, N)
            self.own[layer][c] = self.base_own[layer][c]
            self.keep[layer][c] = self.base_keep[layer][c]
        again = set()
        for q in set(q + d for q in area for d in ring):
            again |= self.over.get(q, set())
        lib = kernel()
        at = [(self.own[i].buffer_info()[0], self.keep[i].buffer_info()[0]) for i in self.sheets]
        for k in again:
            n, _t, _v, marks, _p = self.links[k]
            for layer, cells, _n in marks:
                lib.mark(at[layer][0], at[layer][1], W, self.H, cells.buffer_info()[0], len(cells), n, CLEAR, BLOCK, SHARED)
        self.gather()
        return nets

    def gather(self):
        """The track and via lists, from the fixed part and the connections that are left."""
        self.tracks, self.vias = list(self.base_tracks), list(self.base_vias)
        seen = set(self.vias)
        for k in sorted(self.links):
            _n, tracks, vias, _m, _p = self.links[k]
            self.tracks += tracks
            for v in vias:
                if v not in seen:
                    seen.add(v)
                    self.vias.append(v)

    def in_the_way(self, n, path):
        """The connections of other nets that a path runs into, or comes too close to."""
        W, N = self.W, self.N
        hit = set()
        for k, (layer, i, j) in enumerate(path):
            c = self.idx(i, j)
            via = (k > 0 and path[k - 1][0] != layer) or (k + 1 < len(path) and path[k + 1][0] != layer)
            for lay in (self.sheets if via else (layer,)):
                own = self.own[lay]
                for cc in (self.disk(c, VIA_R) if via else (c,)):
                    if self.ok(n, lay, cc):
                        continue
                    ci, cj = cc % W, cc // W
                    for dj in range(-CLEAR, CLEAR + 1):
                        for di in range(-CLEAR, CLEAR + 1):
                            if 0 <= ci + di < W and 0 <= cj + dj < self.H:
                                q = (cj + dj) * W + ci + di
                                if own[q] and own[q] != n:
                                    hit |= self.over.get(lay * N + q, set())
        return set(k for k in hit if self.links[k][0] != n)

    def islands(self, net, pads):
        """The pieces the copper of a net is in now: a list of (pads, nodes), the largest first. Two things are joined only
        where they share a cell of their centre lines, or where a centre line is on a pad: copper that merely comes near does not count."""
        n, N = self.nid(net), self.N
        things = []                             # (pad or None, cells)
        for p in pads:
            own = set(k * N + c for k in (self.sheets if p.th else (0,)) for c in self.pad_cells[id(p)])
            things.append((p, own | set(self.escape.get(id(p), ()))))
        things += [(None, cells) for cells in self.pre_lines.get(net, ())]
        things += [(None, self.links[k][4]) for k in self.mine.get(n, ()) if k in self.links]
        for x, y, other in self.vias:
            if other == net:
                c = self.idx(*self.cell(x, y))
                things.append((None, set(k * N + c for k in self.sheets)))
        parent = list(range(len(things)))

        def find(a):
            while parent[a] != a:
                parent[a] = parent[parent[a]]
                a = parent[a]
            return a
        first = {}
        for k, (_p, cells) in enumerate(things):
            for c in cells:
                if c in first:
                    a, b = find(first[c]), find(k)
                    if a != b:
                        parent[b] = a
                else:
                    first[c] = k
        out = {}
        for k, (p, cells) in enumerate(things):
            some, nodes = out.setdefault(find(k), ([], set()))
            if p is not None:
                some.append(p)
            nodes |= cells
        out = [(some, sorted(nodes)) for some, nodes in out.values() if some]
        out.sort(key=lambda x: (-len(x[0]), -len(x[1]), x[1][0]))
        return out

    def negotiate(self, log=None, rounds=None):
        """Finishes what route_all left open. An open net is joined through other nets if it must; each connection it pushed
        out is queued and mended the same way, until none is left. Only the connection in the way goes, not its whole net."""
        import collections
        rounds = rounds or int(os.environ.get('COLDREAD_ROUNDS', 12000))
        nets = {}
        for pad in self.board.pads():
            if pad.net and pad.net not in self.planes:
                nets.setdefault(pad.net, []).append(pad)
        nets = dict((k, v) for k, v in nets.items() if len(v) > 1)
        self.mine = collections.defaultdict(set)
        for k, link in self.links.items():
            self.mine[link[0]].add(k)
        queue = collections.deque(net for net in nets if len(self.islands(net, nets[net])) > 1)
        waiting, count, stuck = set(queue), 0, set()
        while queue and count < rounds:
            net = queue.popleft()
            waiting.discard(net)
            n, r = self.nid(net), self.wide.get(net, 0)
            while count < rounds:
                parts = self.islands(net, nets[net])
                if len(parts) < 2:
                    break
                count += 1
                pads, nodes = parts[-1]
                tree = set(q for _p, more in parts[:-1] for q in more)
                here = pads[0]
                goal = min((q for p_, _ in parts[:-1] for q in p_), key=lambda q: abs(q.center[0] - here.center[0]) + abs(q.center[1] - here.center[1])).center
                path = self.search(n, here, tree, goal, 0, 20000000, 1.15, nodes, rip=True, only=True)
                if path is None:
                    stuck.add(net)
                    break
                pushed = self.take_back(self.in_the_way(n, path), path, n)
                at = self.begin()
                self.commit(n, None, path, r)
                for node in (path[0], path[-1]):
                    q = node[0] * self.N + self.idx(node[1], node[2])
                    for p_ in nets[net]:
                        if (p_.th or node[0] == 0) and q % self.N in self.pad_cells[id(p_)]:
                            self.stub(n, p_, node)
                            break
                self.end(n, at, path)
                self.mine[n].add(self.next_link - 1)
                for k in pushed:
                    other = self.net_name[k]
                    if other not in waiting and other != net:
                        waiting.add(other)
                        queue.append(other)
                if log and count % 250 == 0:
                    log('    mending: %d connections laid, %d nets waiting' % (count, len(queue)))
        self.gather()
        self.failed = []
        for net, pads in nets.items():
            for some, _nodes in self.islands(net, pads)[1:]:
                self.failed.append((some[0].ref, some[0].pin, net))
        if log:
            log('    mending: %d connections laid, %d open%s' % (count, len(self.failed), ', no way at all for ' + ', '.join(sorted(stuck)) if stuck else ''))

    def stub(self, n, pad, node):
        layer, i, j = node
        x, y = i * G, j * G
        cx, cy = pad.center
        if abs(x - cx) + abs(y - cy) > 1e-6:
            self.tracks.append((layer, [(cx, cy), (x, y)], 0.2, self.net_name[n]))

    def astar(self, n, pad, tree, goal, r, limit=400000, weight=1.3, starts=()):
        return self.search(n, pad, tree, goal, r, limit, weight, starts)

    def search(self, n, pad, tree, goal, r, limit, weight, starts=(), rip=False, only=False):
        """Weighted A* from a pad, or from its escape, to any cell of the tree. One state per cell and layer: the
        direction a cell was first reached from is remembered and turns are charged against it, which keeps
        tracks straight without multiplying the search by eight. The loop itself is in route_kernel.rs."""
        N = self.N
        lib = kernel()
        ptr = lambda a, kind=ctypes.c_uint8: (kind * len(a)).from_buffer(a)      # noqa: E731
        mask = bytearray(len(self.sheets) * N)
        for node in tree:
            mask[node] = 1
        nodes = sorted(starts) if only else sorted(set([layer * N + c for c in self.pad_cells[id(pad)] for layer in (self.sheets if pad.th else (0,))]) | set(starts))
        first = (ctypes.c_int32 * len(nodes))(*nodes)
        out = (ctypes.c_int32 * (len(self.sheets) * N))()
        base_own, base_keep = (self.base_own, self.base_keep) if rip else (self.own, self.keep)
        job = Job(w=self.W, h=self.H, net=n, side=self.isonet[n], rip=1 if rip else 0, via_r=VIA_R, wide=r, limit=limit,
                  via_cost=VIA_COST, weight=weight, toll=TOLL, gx=goal[0] / G, gy=goal[1] / G,
                  sx=pad.center[0] / G, sy=pad.center[1] / G, neck=(1.6 / G) ** 2, n_starts=len(nodes), layers=len(self.sheets))
        arrays = [ptr(a, ctypes.c_uint16) for a in (*self.own, *self.keep, *base_own, *base_keep)] + [ptr(a) for a in (self.zone, self.smd, self.drilled(n), mask)]
        address = [ctypes.addressof(a) for a in arrays]
        k = len(self.sheets)
        for i in range(k):
            job.own[i], job.keep[i], job.base_own[i], job.base_keep[i] = address[i], address[k + i], address[2 * k + i], address[3 * k + i]
        job.zone, job.smd, job.drill, job.tree = address[4 * k:4 * k + 4]
        job.hist, job.starts = self.hist.buffer_info()[0], ctypes.addressof(first)
        length = lib.search(ctypes.byref(job), out)
        if not length:
            return None
        return [(node // N, node % N % self.W, node % N // self.W) for node in out[:length]]

    def commit(self, n, layer_override, path, r):
        """Lays a path down as tracks. A supply net asked for at width r keeps that width only
        where the whole width is clear; elsewhere it necks down, cell by cell."""
        runs, last = [], None
        for layer, i, j in path:
            if layer_override is not None:
                layer = layer_override
            c = self.idx(i, j)
            rr = 0
            if r:
                rr = r if self.ok_wide(n, layer, c, r) else 1 if r > 1 and self.ok_wide(n, layer, c, 1) else 0
            if last is not None and layer != last:
                self.place_via(n, i, j)             # a via where the layer changes
            if not runs or runs[-1][0] != layer:
                runs.append((layer, rr, [(i, j)]))
            elif runs[-1][1] == rr:
                runs[-1][2].append((i, j))
            elif rr > runs[-1][1]:
                runs[-1][2].append((i, j))          # the step between two widths is drawn at the narrower one
                runs.append((layer, rr, [(i, j)]))
            else:
                runs.append((layer, rr, [runs[-1][2][-1], (i, j)]))
            last = layer
            self.mark(layer, self.disk(c, rr) if rr else [c], n)
        for layer, rr, pts in runs:
            if len(pts) < 2:
                continue
            simple = [pts[0]]
            for k in range(1, len(pts) - 1):
                a, b, c = simple[-1], pts[k], pts[k + 1]
                if (b[0] - a[0]) * (c[1] - b[1]) != (b[1] - a[1]) * (c[0] - b[0]):
                    simple.append(b)
            simple.append(pts[-1])
            self.tracks.append((layer, [(i * G, j * G) for i, j in simple], 0.2 + 0.4 * rr, self.net_name[n]))

    # ---------------------------------------------------------- pours
    def pour(self, net, layers=(0, 1), clear=2):
        """Floods a ground net over its own domain on both layers, keeping clear of other
        copper, and drops every island that touches no copper of the net."""
        n = self.nid(net)
        d = self.isonet[n]
        W, H, N = self.W, self.H, self.N
        zone = self.zone
        self.pours[net] = {}
        for layer in layers:
            own = self.own[layer]
            grown = bytearray(N)
            high = set(self.nid(x) for x in self.hv)
            reach = [(di, dj) for dj in range(-HV_CLEAR - 1, HV_CLEAR + 2) for di in range(-HV_CLEAR - 1, HV_CLEAR + 2)]
            for c in range(N):
                o = own[c]
                if o == BLOCK or (o and o != n):
                    grown[c] = 1
                    if o in high and (c % W == 0 or own[c - 1] != o or own[c + 1] != o or own[c - W] != o or own[c + W] != o):
                        i, j = c % W, c // W
                        for di, dj in reach:
                            if 0 <= i + di < W and 0 <= j + dj < H:
                                grown[(j + dj) * W + i + di] = 1
            for _ in range(clear):
                nxt = bytearray(grown)
                for c in range(N):
                    if grown[c]:
                        i, j = c % W, c // W
                        if i > 0:
                            nxt[c - 1] = 1
                        if i < W - 1:
                            nxt[c + 1] = 1
                        if j > 0:
                            nxt[c - W] = 1
                        if j < H - 1:
                            nxt[c + W] = 1
                grown = nxt
            fill = bytearray(N)
            for c in range(N):
                if not grown[c] and zone[c] == d:
                    fill[c] = 1
            seen = bytearray(N)
            keepc = bytearray(N)
            for c in range(N):
                if fill[c] and not seen[c]:
                    stack, comp, anchored = [c], [], False
                    seen[c] = 1
                    while stack:
                        x = stack.pop()
                        comp.append(x)
                        if own[x] == n:
                            anchored = True
                        i, j = x % W, x // W
                        for y in ((x - 1) if i > 0 else -1, (x + 1) if i < W - 1 else -1, (x - W) if j > 0 else -1, (x + W) if j < H - 1 else -1):
                            if y >= 0 and fill[y] and not seen[y]:
                                seen[y] = 1
                                stack.append(y)
                    if anchored and len(comp) > 30:
                        for x in comp:
                            keepc[x] = 1
            self.pours[net][layer] = rects(keepc, W, H)
            self.pour_mask[(net, layer)] = keepc

    def plane_tree(self, net):
        """Every outer-layer cell of a plane net that reaches its plane: vias, through-hole
        pads, and the pads and tracks that touch them."""
        n = self.nid(net)
        W, H, N = self.W, self.H, self.N
        seeds = []
        for x, y, vnet in self.vias:
            if vnet == net:
                c = self.idx(*self.cell(x, y))
                seeds += [k * N + c for k in self.sheets]
        for pad in self.board.pads():
            if pad.net == net and pad.th:
                for c in self.pad_cells[id(pad)]:
                    seeds += [k * N + c for k in self.sheets]
        tree, stack = set(seeds), list(seeds)
        while stack:
            node = stack.pop()
            layer, c = divmod(node, N)
            i, j = c % W, c // W
            own = self.own[layer]
            for dj in (-1, 0, 1):
                jj = j + dj
                if jj < 0 or jj >= H:
                    continue
                for di in (-1, 0, 1):
                    ii = i + di
                    if ii < 0 or ii >= W:
                        continue
                    k = jj * W + ii
                    if own[k] == n and layer * N + k not in tree:
                        tree.add(layer * N + k)
                        stack.append(layer * N + k)
        return tree

    def join_plane(self, net, log=None):
        """Pads of a plane net that got no via are joined by a track to copper that has one."""
        n = self.nid(net)
        failed = []
        tree = self.plane_tree(net)
        loose = [p for p in self.board.pads() if p.net == net and not p.th and self.pad_cells[id(p)][0] not in tree]
        for pad in loose:
            if self.pad_cells[id(pad)][0] in tree:
                continue
            self.connections += 1
            if not tree:
                failed.append((pad.ref, pad.pin, net))
                continue
            path = self.astar(n, pad, tree, self.board_centre(tree, pad), 0, limit=400000)
            if path is None:
                path = self.astar(n, pad, tree, self.board_centre(tree, pad), 0, limit=3000000, weight=1.6)
            if path is None:
                failed.append((pad.ref, pad.pin, net))
                continue
            self.commit(n, None, path, 0)
            self.routed += 1
            tree = self.plane_tree(net)
        if log and loose:
            log('    %s: %d pad(s) without a via, %d joined by track' % (net, len(loose), len(loose) - len(failed)))
        return failed

    def board_centre(self, tree, pad):
        """A point of the main ground copper near the pad: the A* heuristic aims at it."""
        px, py = pad.center
        best, where = None, (px, py)
        W, N = self.W, self.N
        for node in tree:
            c = node % N
            x, y = (c % W) * G, (c // W) * G
            d = (x - px) ** 2 + (y - py) ** 2
            if best is None or d < best:
                best, where = d, (x, y)
        return where

    def stats(self):
        length = 0.0
        for layer, pts, width, net in self.tracks:
            for a, b in zip(pts, pts[1:]):
                length += math.hypot(b[0] - a[0], b[1] - a[1])
        return dict(connections=self.connections, routed=self.routed, failed=len(self.failed),
                    vias=len(self.vias), length=length, tracks=len(self.tracks))


def rects(mask, W, H):
    """Run-length rectangles of a cell mask, merged down the rows. In mm, cell-centred."""
    out = []
    active = {}
    for j in range(H + 1):
        runs = []
        if j < H:
            i = 0
            base = j * W
            while i < W:
                if mask[base + i]:
                    s = i
                    while i < W and mask[base + i]:
                        i += 1
                    runs.append((s, i - 1))
                else:
                    i += 1
        nxt = {}
        for run in runs:
            if run in active:
                nxt[run] = active.pop(run)
            else:
                nxt[run] = j
        for (s, e), j0 in active.items():
            out.append(((s - 0.5) * G, (j0 - 0.5) * G, (e + 0.5) * G, (j - 0.5) * G))
        active = nxt
    return out


def inside(poly, x, y):
    c = False
    n = len(poly)
    for k in range(n):
        x1, y1 = poly[k]
        x2, y2 = poly[(k + 1) % n]
        if (y1 > y) != (y2 > y):
            t = (y - y1) / (y2 - y1)
            if x < x1 + t * (x2 - x1):
                c = not c
    return c


def seg_dist(px, py, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    t = 0.0 if dx == dy == 0 else max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - ax - t * dx, py - ay - t * dy)


def dist_to_poly(poly, x, y):
    return min(seg_dist(x, y, poly[k][0], poly[k][1], poly[(k + 1) % len(poly)][0], poly[(k + 1) % len(poly)][1]) for k in range(len(poly)))


def near_poly(poly, x, y, d):
    return dist_to_poly(poly, x, y) <= d


def ring_poly(cx, cy, r, n=24):
    return [(cx + r * math.cos(2 * math.pi * k / n), cy + r * math.sin(2 * math.pi * k / n)) for k in range(n)]


def mst_length(pads):
    pts = [p.center for p in pads]
    if len(pts) < 2:
        return 0.0
    used = [pts[0]]
    rest = pts[1:]
    total = 0.0
    while rest:
        best = min(((math.hypot(a[0] - b[0], a[1] - b[1]), b) for a in used for b in rest))
        total += best[0]
        used.append(best[1])
        rest.remove(best[1])
    return total


def placement_key(board):
    """Changes whenever a pad, its net, the board outline or a domain changes: everything the router starts from."""
    import hashlib
    digest = hashlib.sha256()
    for pad in board.pads():
        digest.update(('%s|%s|%s|%s|%s|%s;' % (pad.ref, pad.pin, pad.net, pad.th, pad.drill,
                                              ','.join('%.3f:%.3f' % p for p in pad.poly))).encode())
    digest.update(repr((board.outline, board.holes, board.slots, board.plane_layers, board.planes, board.paint, sorted(board.net_domain.items()),
                        board.keepouts_top, board.fiducials, board.route_keepouts, sorted(board.wide.items()), sorted(board.hv), getattr(board, 'preroutes', []), getattr(board, 'escapes', []))).encode())
    return digest.hexdigest()[:16]


def grounds(board):
    return [g for g in (board.ground(i) for i in range(len(board.domain_names))) if g]


def route_path(board):
    import os
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.join(os.path.dirname(here), 'layout', '%s.route.json' % board.name)


def attempt(board, first=(), log=None):
    r = Route(board, board.planes)
    r.log = log
    r.prepare()
    r.preroute()
    rows = set(x[1] for x in getattr(board, 'power', ()))
    r.drawn_rows = set(v for v in r.vias if v[2] in rows)        # rows of vias drawn for current: all of them stay
    r.fanout()
    r.auto_escapes()
    for net in sorted(r.planes):
        r.failed += r.join_plane(net, log)
    planes_open = list(r.failed)
    r.plane_connections = r.connections
    r.snapshot()
    solid = [n for n in getattr(board, 'lay_first', ())]
    if solid:                                       # laid before the rest and then never taken back
        r.route_all(solid, only=set(solid))
        planes_open += [f for f in r.failed if f not in planes_open]
        r.snapshot()
    r.route_all(first, skip=set(solid))
    if len(r.failed) > len(planes_open):
        r.negotiate(log)
        r.failed += [f for f in planes_open if f[2] in r.planes]
    count = {}
    for pad in board.pads():
        if pad.net and pad.net not in r.planes:
            count[pad.net] = count.get(pad.net, 0) + 1
    r.connections = r.plane_connections + sum(k - 1 for k in count.values())
    r.routed = r.connections - len(r.failed)
    while r.trim():
        pass
    r.pour('GND')
    return r


def route_fresh(board, log=print, tries=None):
    """Routes the board; while connections stay open, routes it again with the nets that
    failed moved to the front of the queue. Returns the best attempt."""
    import os
    tries = tries or int(os.environ.get('COLDREAD_TRIES', 6))
    best, first = None, [n for n in os.environ.get('COLDREAD_FIRST', '').split(',') if n] or list(getattr(board, 'route_first', ()))
    for k in range(tries):
        r = attempt(board, first, log)
        open_nets = sorted(set(f[2] for f in r.failed))
        log('  attempt %d: %d of %d connections, %d open in %s' % (k + 1, r.routed, r.connections, len(r.failed), open_nets or 'no net'))
        if best is None or len(r.failed) < len(best.failed):
            best = r
        if not r.failed:
            break
        new = [n for n in open_nets if n not in first]
        if not new:
            first = open_nets + [n for n in first if n not in open_nets]
        else:
            first = new + first
    return best


def save(board, r):
    import json
    import os
    summary = r.stats()
    summary['length'] = round(summary['length'], 1)
    data = {'board': board.name, 'placement': placement_key(board),
            'router': 'A* on a 0.2 mm grid, two signal layers, planes on the inner layers; see pcb_route.py',
            'planes': sorted(r.planes), 'summary': summary, 'open': [list(f) for f in r.failed],
            'tracks': [[layer, [[round(x, 2), round(y, 2)] for x, y in pts], round(width, 2), net] for layer, pts, width, net in r.tracks],
            'vias': [[round(x, 2), round(y, 2), net] for x, y, net in r.vias],
            'pours': dict((net, dict((str(layer), [[round(v, 2) for v in rect] for rect in rects_]) for layer, rects_ in layers.items()))
                          for net, layers in sorted(r.pours.items()))}
    path = route_path(board)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as handle:
        json.dump(data, handle, separators=(',', ':'))
    return Result(data)


def load(board, strict=True):
    """The stored route of a board. Refuses a route made for a different placement."""
    import json
    import os
    path = route_path(board)
    if not os.path.exists(path):
        raise SystemExit('%s has no stored route: run pcb_route.py %s' % (board.name, board.name))
    with open(path, encoding='utf-8') as handle:
        data = json.load(handle)
    if strict and data.get('placement') != placement_key(board):
        raise SystemExit('the stored route of %s was made for a different placement: run pcb_route.py %s' % (board.name, board.name))
    return Result(data)


class Result(object):
    """What the checker and the drawings need from a route."""

    def __init__(self, data):
        self.tracks = [(layer, [tuple(p) for p in pts], width, net) for layer, pts, width, net in data['tracks']]
        self.vias = [tuple(v) for v in data['vias']]
        self.pours = dict((net, dict((int(layer), [tuple(r) for r in rects_]) for layer, rects_ in layers.items()))
                          for net, layers in data['pours'].items())
        self.failed = [tuple(f) for f in data['open']]
        self.planes = data['planes']
        self.grounds = self.planes
        self.summary = data['summary']
        self.placement = data.get('placement')

    def stats(self):
        return self.summary


if __name__ == '__main__':
    import sys
    import time
    sys.dont_write_bytecode = True
    import layouts as boards
    for name in (sys.argv[1:] or list(boards.ORDER)):
        started = time.time()
        board = boards.build(name)
        print('%s: routing' % name, flush=True)
        r = route_fresh(board, log=lambda text: print(text, flush=True))
        if os.environ.get('COLDREAD_KEEP_BEST') and os.path.exists(route_path(board)):
            try:
                old = load(board)
            except SystemExit:
                old = None
            if old and len(old.failed) <= len(r.failed):
                print('%s: %d open, the stored route has %d: kept' % (name, len(r.failed), len(old.failed)))
                continue
        result = save(board, r)
        print('%s: %s  open %d  %.0f s' % (name, result.summary, len(result.failed), time.time() - started), flush=True)
