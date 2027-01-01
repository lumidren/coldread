# -*- coding: utf-8 -*-
"""Checks a stored route against the netlist, from the copper alone.

    python hardware/tools/pcb_check.py            all boards; exit code 1 on any error

The router keeps its own count of what it connected. This does not trust it.
It rebuilds the finished copper (pads, tracks, vias, the ground pours and both
inner planes) and asks:

  shorts      does copper of two different nets touch?
  clearance   is any track, via or pour closer than 0.15 mm to copper of another net?
              (grid cells for copper against copper, exact outlines against pads)
  planes      each inner plane is rebuilt as the board area minus an antipad around every
              via and through-hole pad of another net. Is the plane still one piece, and
              does every via and through-hole pad of the plane's net land on it?
  opens       is every pad of a net in one piece? For signals, from the exact outlines of tracks, vias
              and pads. For ground and the supplies, by flood-filling the copper, with the inner planes
              joining only what really lands on the same piece of plane.
  high volts  is any copper of a high-voltage net closer than 1.0 mm to other copper on its layer, or a
              barrel of one closer than 1.0 mm to a plane? Pads of one part are left out: the package sets those.
  amperes     the narrowest point on the widest way between two pads of a power net: is it wide enough?
              board.power lists the ways. A plated 0.3 mm via counts as 0.8 mm of track.
  mechanics   overlapping pads, overlapping bodies, copper too near the board edge or a
              mounting hole, copper under the Pico on the top layer.

A board is clean when every list is empty and the route file lists no open connection.
"""
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import pcb_model as M  # noqa: E402
import pcb_route as R  # noqa: E402
from pcb_route import G, VIA_R  # noqa: E402

MIN_CLEAR = 0.15        # mm, copper of one net to copper of another
EDGE = 0.3              # mm, copper to the board edge
HOLE = 0.5              # mm, copper to the wall of a mounting hole
ANTIPAD = 0.25          # mm, plane copper to the pad of a barrel of another net
HIGH = 1.0              # mm, high-voltage copper to anything else


def seg_seg(a, b, c, d):
    """Distance between segments ab and cd."""
    def cross(o, p, q):
        return (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
    d1, d2, d3, d4 = cross(c, d, a), cross(c, d, b), cross(a, b, c), cross(a, b, d)
    if ((d1 > 0) != (d2 > 0)) and ((d3 > 0) != (d4 > 0)) and d1 * d2 != 0 and d3 * d4 != 0:
        return 0.0
    return min(R.seg_dist(a[0], a[1], c[0], c[1], d[0], d[1]), R.seg_dist(b[0], b[1], c[0], c[1], d[0], d[1]),
               R.seg_dist(c[0], c[1], a[0], a[1], b[0], b[1]), R.seg_dist(d[0], d[1], a[0], a[1], b[0], b[1]))


def seg_poly(a, b, poly):
    if R.inside(poly, a[0], a[1]) or R.inside(poly, b[0], b[1]):
        return 0.0
    n = len(poly)
    return min(seg_seg(a, b, poly[k], poly[(k + 1) % n]) for k in range(n))


def extent(poly):
    xs, ys = [p[0] for p in poly], [p[1] for p in poly]
    return min(xs), min(ys), max(xs), max(ys)


def check(board, route):
    grid = R.Route(board, route.grounds)
    W, H, N = grid.W, grid.H, grid.N
    sheets = range(board.sheets)            # layers of tracks: top, bottom, then the inner ones
    net_of = [[0] * N for _ in sheets]      # which net's copper is on each cell, per layer
    is_pad = [bytearray(N) for _ in sheets]
    routed = [bytearray(N) for _ in sheets]   # tracks, vias and pours: the copper the router added
    ids, names = {}, {}

    def nid(net):
        if net not in ids:
            ids[net] = len(ids) + 1
            names[ids[net]] = net
        return ids[net]
    shorts = set()

    def put(layer, cells, n, pad=False):
        cell = net_of[layer]
        for c in cells:
            if cell[c] and cell[c] != n:
                if pad and is_pad[layer][c]:
                    continue                    # pad against pad is judged on the exact outlines, below
                shorts.add((names[cell[c]], names[n], round((c % W) * G, 1), round((c // W) * G, 1), layer))
            cell[c] = n

    pad_cells, unconnected, pad_ref = {}, 0, [{} for _ in sheets]
    for pad in board.pads():
        cells = grid.poly_cells(pad.poly, grow=0.1)
        pad_cells[id(pad)] = cells
        if pad.net:
            n = nid(pad.net)
        else:
            unconnected += 1
            n = nid('unconnected pad %s.%s' % (pad.ref, pad.pin))
        for layer in (sheets if pad.th else (0,)):
            put(layer, cells, n, pad=True)
            for c in cells:
                is_pad[layer][c] = 1
                pad_ref[layer][c] = pad.ref
    segments = []                           # (layer, a, b, half width, net)
    for layer, pts, width, net in route.tracks:
        r = int(round((width - 0.2) / 0.4)) if width > 0.2 else 0
        cells = []
        for a, b in zip(pts, pts[1:]):
            segments.append((layer, a, b, width / 2.0, net))
            i0, j0 = grid.cell(*a)
            i1, j1 = grid.cell(*b)
            steps = max(abs(i1 - i0), abs(j1 - j0)) or 1
            for s in range(steps + 1):
                c = grid.idx(i0 + (i1 - i0) * s // steps, j0 + (j1 - j0) * s // steps)
                cells += grid.disk(c, r) if r else [c]
        put(layer, cells, nid(net))
        for c in cells:
            routed[layer][c] = 1
    via_cells = []
    for x, y, net in route.vias:
        c = grid.idx(*grid.cell(x, y))
        cells = grid.disk(c, VIA_R)
        via_cells.append((c, net))
        for layer in sheets:
            put(layer, cells, nid(net))
            for k in cells:
                routed[layer][k] = 1
            segments.append((layer, (x, y), (x, y), 0.3, net))
    pour = [[0] * N for _ in sheets]               # net id of the pour on each cell
    for net, layers in route.pours.items():
        n = nid(net)
        for layer, rects in layers.items():
            for x0, y0, x1, y1 in rects:
                i0, j0 = int(round(x0 / G + 0.5)), int(round(y0 / G + 0.5))
                i1, j1 = int(round(x1 / G - 0.5)), int(round(y1 / G - 0.5))
                for j in range(max(0, j0), min(H - 1, j1) + 1):
                    base = j * W
                    for i in range(max(0, i0), min(W - 1, i1) + 1):
                        c = base + i
                        other = net_of[layer][c]
                        if other and other != n:
                            shorts.add((names[other], net + ' pour', round(i * G, 1), round(j * G, 1), layer))
                        if pour[layer][c] and pour[layer][c] != n:
                            shorts.add((names[pour[layer][c]] + ' pour', net + ' pour', round(i * G, 1), round(j * G, 1), layer))
                        pour[layer][c] = n
    copper = [[net_of[layer][c] or pour[layer][c] for c in range(N)] for layer in sheets]

    # ---- clearance on the grid: copper of two nets in neighbouring cells
    close = set()
    for layer in sheets:
        cell, pads_here = copper[layer], is_pad[layer]
        for c in range(N):
            n = cell[c]
            if not n:
                continue
            i = c % W
            for k in (c + 1 if i < W - 1 else -1, c + W if c + W < N else -1, c + W + 1 if i < W - 1 and c + W + 1 < N else -1,
                      c + W - 1 if i > 0 and c + W - 1 < N else -1):
                if k >= 0 and cell[k] and cell[k] != n and not (pads_here[c] and pads_here[k]):
                    close.add((tuple(sorted((names[n], names[cell[k]]))), round(i * G, 1), round((c // W) * G, 1), layer))
    # ---- clearance on the exact outlines: every track and via against every pad of another net
    buckets = {}
    for pad in board.pads():
        x0, y0, x1, y1 = extent(pad.poly)
        for bx in range(int(x0 // 2) - 1, int(x1 // 2) + 2):
            for by in range(int(y0 // 2) - 1, int(y1 // 2) + 2):
                buckets.setdefault((bx, by), []).append(pad)
    smallest = 99.0
    for layer, a, b, half, net in segments:
        seen = set()
        for bx in range(int(min(a[0], b[0]) // 2), int(max(a[0], b[0]) // 2) + 1):
            for by in range(int(min(a[1], b[1]) // 2), int(max(a[1], b[1]) // 2) + 1):
                for pad in buckets.get((bx, by), ()):
                    if id(pad) in seen or pad.net == net or (layer and not pad.th):
                        continue
                    seen.add(id(pad))
                    gap = seg_poly(a, b, pad.poly) - half
                    smallest = min(smallest, gap)
                    if gap < MIN_CLEAR - 1e-6:
                        close.add((tuple(sorted((net, '%s.%s %s' % (pad.ref, pad.pin, pad.net or 'unconnected')))), round(a[0], 1), round(a[1], 1), layer))

    # ---- high voltage: a wider gap, measured cell to cell
    high, smallest_high = set(), 99.0
    hot = set(ids[x] for x in board.hv if x in ids)
    if hot:
        k = int(HIGH / G) + 2
        ring = sorted((math.hypot(di, dj) * G - 0.2, di, dj) for dj in range(-k, k + 1) for di in range(-k, k + 1) if di or dj)
        ring = [(gap, di, dj) for gap, di, dj in ring if gap < HIGH + 0.25]
        for layer in sheets:
            cell = copper[layer]
            for c in range(W, N - W):
                n = cell[c]
                if n not in hot or (cell[c - 1] == n and cell[c + 1] == n and cell[c - W] == n and cell[c + W] == n):
                    continue
                i, j = c % W, c // W
                for gap, di, dj in ring:
                    if not (0 <= i + di < W and 0 <= j + dj < H):
                        continue
                    q = (j + dj) * W + i + di
                    m = cell[q]
                    if m and m != n:
                        a, b = pad_ref[layer].get(c), pad_ref[layer].get(q)
                        if a and a == b:
                            continue
                        smallest_high = min(smallest_high, gap)
                        if gap < HIGH - 0.15:            # cells may reach 0.1 mm past the real copper of a pad
                            high.add('%s to %s is %.2f mm at %.1f, %.1f' % (names[n], names[m], gap, i * G, j * G))
                        break

    # ---- connectivity: components of same-net copper; node = layer * N + cell
    parent = {}

    def find(a):
        root = a
        while parent.get(root, root) != root:
            root = parent[root]
        while parent.get(a, a) != root:
            parent[a], a = root, parent[a]
        return root

    def join(a, b):
        ra, rb = find(a), find(b)
        if ra != rb:
            parent[ra] = rb
    for layer in sheets:
        cell = copper[layer]
        off = layer * N
        for c in range(N):
            n = cell[c]
            if not n:
                continue
            i = c % W
            for k in (c + 1 if i < W - 1 else -1, c + W if c + W < N else -1):
                if k >= 0 and cell[k] == n:
                    join(off + c, off + k)
            # a diagonal step is a connection between two cells of track, via or pad copper;
            # two pour rectangles that only touch at a corner are not connected
            if net_of[layer][c] == n:
                for k in (c + W + 1 if i < W - 1 and c + W + 1 < N else -1, c + W - 1 if i > 0 and c + W - 1 < N else -1):
                    if k >= 0 and net_of[layer][k] == n:
                        join(off + c, off + k)
    for c, net in via_cells:
        for k in sheets[1:]:
            join(c, k * N + c)
    for pad in board.pads():
        if pad.th:
            for c in pad_cells[id(pad)]:
                for k in sheets[1:]:
                    join(c, k * N + c)
    # ---- inner planes: the board area minus the antipads of every foreign barrel
    plane_errors, plane_pieces = [], {}
    edge = R.Route(board, route.planes)
    edge.prepare()
    solid = bytearray(1 if edge.own[1][c] != R.BLOCK or is_pad[1][c] else 0 for c in range(N))
    for hx, hy, r in board.holes:
        for c in grid.poly_cells(R.ring_poly(hx, hy, r + 0.5)):
            solid[c] = 0
    barrels = []                                # (centre cell, pad radius in mm, net)
    for c, net in via_cells:
        barrels.append((c, 0.3, net))
    for pad in board.pads():
        if pad.th:
            x0, y0, x1, y1 = extent(pad.poly)
            barrels.append((grid.idx(*grid.cell(*pad.center)), max(x1 - x0, y1 - y0) / 2.0, pad.net))
    for plane in route.planes:
        mask = bytearray(solid)
        for c, radius, net in barrels:
            if net == plane:
                continue
            reach = radius + (HIGH if net in board.hv else ANTIPAD)
            k = int(reach / G) + 1
            i, j = c % W, c // W
            for dj in range(-k, k + 1):
                jj = j + dj
                if jj < 0 or jj >= H:
                    continue
                for di in range(-k, k + 1):
                    ii = i + di
                    if 0 <= ii < W and (di * di + dj * dj) * G * G <= reach * reach + 1e-9:
                        mask[jj * W + ii] = 0
        label = [0] * N
        sizes = [0]
        for c0 in range(N):
            if mask[c0] and not label[c0]:
                sizes.append(0)
                piece = len(sizes) - 1
                label[c0] = piece
                stack = [c0]
                while stack:
                    c = stack.pop()
                    sizes[piece] += 1
                    i = c % W
                    for k in (c - 1 if i > 0 else -1, c + 1 if i < W - 1 else -1, c - W, c + W):
                        if 0 <= k < N and mask[k] and not label[k]:
                            label[k] = piece
                            stack.append(k)
        main = max(range(1, len(sizes)), key=lambda p: sizes[p]) if len(sizes) > 1 else 0
        landed = {}
        mine = [(c, radius) for c, radius, net in barrels if net == plane]
        for c, radius in mine:
            piece = label[c]
            if not piece:
                plane_errors.append('%s barrel at %.1f, %.1f does not land on the %s plane' % (plane, (c % W) * G, (c // W) * G, plane))
                continue
            if piece != main:
                plane_errors.append('%s barrel at %.1f, %.1f lands on a cut-off piece of the %s plane' % (plane, (c % W) * G, (c // W) * G, plane))
            if piece in landed:
                join(c, landed[piece])
            else:
                landed[piece] = c
        plane_pieces[plane] = {'barrels': len(mine), 'pieces_used': len(landed),
                               'area_main_mm2': round(sizes[main] * G * G, 0) if main else 0.0,
                               'antipads': sum(1 for b in barrels if b[2] != plane)}
    by_net = {}
    for pad in board.pads():
        if pad.net:
            by_net.setdefault(pad.net, []).append(pad)
    exact = touching(board, route)
    opens = []
    for net, pads in by_net.items():
        if len(pads) < 2:
            continue
        groups = {}
        if net not in route.pours and net not in route.planes:      # joined by what really touches, not by neighbouring cells
            for pad in pads:
                groups.setdefault(exact[id(pad)], []).append(pad)
            pads = ()
        for pad in pads:
            # a cell this pad really owns: where two pads sit closer than a cell, the first cell can belong to the neighbour
            mine = [c for c in pad_cells[id(pad)] if net_of[0][c] == ids[net]]
            groups.setdefault(find(mine[0] if mine else pad_cells[id(pad)][0]), []).append(pad)
        if len(groups) > 1:
            main = max(groups.values(), key=len)
            for group in groups.values():
                if group is not main:
                    opens += [(pad.ref, pad.pin, net) for pad in group]

    # ---- mechanics
    mech = set()
    # a fiducial is a 1 mm dot in a 2 mm opening of the mask: nothing else may show in that opening
    for fx, fy in board.fiducials:
        gaps = []
        for p in board.pads():
            xs, ys = [q[0] for q in p.poly], [q[1] for q in p.poly]
            gaps.append((math.hypot(max(min(xs) - fx, 0.0, fx - max(xs)), max(min(ys) - fy, 0.0, fy - max(ys))), '%s.%s' % (p.ref, p.pin)))
        for layer, pts, width, net in route.tracks:
            for (xa, ya), (xb, yb) in zip(pts, pts[1:]) if layer == 0 else ():
                length = (xb - xa) ** 2 + (yb - ya) ** 2
                t = min(1.0, max(0.0, ((fx - xa) * (xb - xa) + (fy - ya) * (yb - ya)) / length)) if length else 0.0
                gaps.append((math.hypot(fx - xa - t * (xb - xa), fy - ya - t * (yb - ya)) - width / 2.0, 'a track of %s' % net))
        gaps += [(math.hypot(fx - x, fy - y) - 0.3, 'a via of %s' % net) for x, y, net in route.vias]
        gap, what = min(gaps)
        if gap < 1.1:
            mech.add('fiducial at %.1f, %.1f is %.2f mm from %s' % (fx, fy, gap, what))
    for layer in sheets:
        cell = copper[layer]
        for c in range(N):
            if not cell[c]:
                continue
            x, y = (c % W) * G, (c // W) * G
            if x < 3.5 or y < 3.5 or x > board.width - 3.5 or y > board.height - 3.5:
                if not R.inside(board.outline, x, y) or R.dist_to_poly(board.outline, x, y) < EDGE + 0.1 - 1e-6:
                    if not is_pad[layer][c]:
                        mech.add('%s within %.1f mm of the board edge' % (names[cell[c]], EDGE))
            for hx, hy, r in board.holes:
                if (x - hx) ** 2 + (y - hy) ** 2 < (r + HOLE + 0.1) ** 2:
                    mech.add('%s within %.1f mm of a mounting hole' % (names[cell[c]], HOLE))
    for x0, y0, x1, y1 in board.keepouts_top:
        for j in range(int(math.ceil((y0 - 0.05) / G)), int(math.floor((y1 + 0.05) / G)) + 1):
            for i in range(int(math.ceil((x0 - 0.05) / G)), int(math.floor((x1 + 0.05) / G)) + 1):
                c = j * W + i
                if routed[0][c] or pour[0][c]:
                    mech.add('top copper under the Pico (%s)' % names[copper[0][c]])
    amps = power_paths(board, route)
    return {'shorts': sorted(shorts), 'amps': ['%s (%s) is %.1f mm wide at its narrowest, %.1f wanted' % x for x in amps if x[2] < x[3] - 1e-6], 'ways': amps, 'close': sorted(close), 'opens': sorted(opens), 'high': sorted(high),
            'pads': pad_overlaps(board), 'bodies': body_overlaps(board) + courtyard_overlaps(board), 'mechanics': sorted(mech),
            'planes': sorted(plane_errors), 'plane_pieces': plane_pieces,
            'smallest_high': round(smallest_high, 2), 'smallest_pad_clearance': round(smallest, 3), 'unconnected_pads': unconnected}


VIA_AS_TRACK = 0.8      # mm of 35 um track with about the copper of the wall of one 0.3 mm via


def power_paths(board, route):
    """[(what, net, width found, width wanted)] for board.power: (what, net, (ref, pin), (ref, pin), mm)."""
    out = []
    for what, net, a, b, want in getattr(board, 'power', ()):
        items = []
        for pad in board.pads():
            if pad.net == net:
                x0, y0, x1, y1 = extent(pad.poly)
                items.append((None if pad.th else (0,), 'pad', pad.poly, 0.0, 99.0, (pad.ref, pad.pin)))
        for layer, pts, width, other in route.tracks:
            if other == net:
                items += [((layer,), 'line', (p, q), width / 2.0, width, None) for p, q in zip(pts, pts[1:])]
        items += [(None, 'line', ((x, y), (x, y)), 0.3, VIA_AS_TRACK, None) for x, y, other in route.vias if other == net]
        edges = []
        for i, (la, ka, sa, ha, wa, _a) in enumerate(items):
            A = extent(sa)
            for j in range(i + 1, len(items)):
                lb, kb, sb, hb, wb, _b = items[j]
                if la and lb and la != lb:
                    continue
                B = extent(sb)
                if B[0] - hb > A[2] + ha or A[0] - ha > B[2] + hb or B[1] - hb > A[3] + ha or A[1] - ha > B[3] + hb:
                    continue
                if ka == 'pad' and kb == 'pad':
                    continue
                if ka == 'pad' or kb == 'pad':
                    poly, (p, q) = (sa, sb) if ka == 'pad' else (sb, sa)
                    gap = seg_poly(p, q, poly)
                else:
                    gap = seg_seg(sa[0], sa[1], sb[0], sb[1])
                if gap <= ha + hb - 0.01:
                    edges.append((min(wa, wb), i, j))
        # a row of vias between the same two pieces of copper carries the sum of them
        meets = {}
        for _w, i, j in edges:
            for v, other in ((i, j), (j, i)):
                if items[v][0] is None and items[v][1] == 'line' and not (items[other][0] is None and items[other][1] == 'line'):
                    meets.setdefault(v, []).append(other)
        rows = {}
        for v, others in meets.items():
            for a_ in others:
                for b_ in others:
                    if a_ < b_:
                        rows[a_, b_] = rows.get((a_, b_), 0) + 1
        edges += [(min(items[i][4], items[j][4], VIA_AS_TRACK * k), i, j) for (i, j), k in rows.items()]
        edges.sort(reverse=True)
        parent = list(range(len(items)))

        def find(x):
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x
        ends = [[k for k, it in enumerate(items) if it[5] == (ref, str(pin))] for ref, pin in (a, b)]
        found = 0.0
        for w, i, j in edges:
            parent[find(i)] = find(j)
            if any(find(x) == find(y) for x in ends[0] for y in ends[1]):
                found = w
                break
        out.append((what, net, round(found, 2), want))
    return out


def touching(board, route):
    """For every pad, a number that it shares with the pads its copper really reaches. Tracks, vias and pads of one net are joined
    when their outlines overlap by at least 0.01 mm, measured on the shapes themselves and not on the grid."""
    items, by_net, parent = [], {}, []

    def add(net, layers, kind, shape, half):
        by_net.setdefault(net, []).append(len(items))
        items.append((layers, kind, shape, half))
        parent.append(len(parent))
        return len(items) - 1

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a
    every = tuple(range(board.sheets))
    mine = {}
    for pad in board.pads():
        mine[id(pad)] = add(pad.net or 'open %s.%s' % (pad.ref, pad.pin), every if pad.th else (0,), 'pad', pad.poly, 0.0)
    for layer, pts, width, net in route.tracks:
        for a, b in zip(pts, pts[1:]):
            add(net, (layer,), 'line', (a, b), width / 2.0)
    for x, y, net in route.vias:
        add(net, every, 'line', ((x, y), (x, y)), 0.3)

    def box(k):
        _l, _kind, shape, half = items[k]
        x0, y0, x1, y1 = extent(shape)
        return x0 - half, y0 - half, x1 + half, y1 + half
    for net, some in by_net.items():
        if net in route.pours or net in route.planes:
            continue
        boxes = sorted((box(k), k) for k in some)
        for i, (A, a) in enumerate(boxes):
            for B, b in boxes[i + 1:]:
                if B[0] > A[2]:
                    break
                if B[1] > A[3] or A[1] > B[3] or not set(items[a][0]) & set(items[b][0]) or find(a) == find(b):
                    continue
                (_la, ka, sa, ha), (_lb, kb, sb, hb) = items[a], items[b]
                if ka == 'pad' and kb == 'pad':
                    gap = min(seg_poly(sa[q], sa[(q + 1) % len(sa)], sb) for q in range(len(sa)))
                elif ka == 'pad' or kb == 'pad':
                    poly, (p, q) = (sa, sb) if ka == 'pad' else (sb, sa)
                    gap = seg_poly(p, q, poly)
                else:
                    gap = seg_seg(sa[0], sa[1], sb[0], sb[1])
                if gap <= ha + hb - 0.01:
                    parent[find(a)] = find(b)
    return dict((k, find(v)) for k, v in mine.items())


def pad_overlaps(board):
    """Pads of different nets whose outlines overlap or come closer than the clearance: a footprint or placement mistake."""
    pads = [(pad, extent(pad.poly)) for pad in board.pads()]
    pads.sort(key=lambda t: t[1][0])
    out = []
    for i, (a, A) in enumerate(pads):
        for b, B in pads[i + 1:]:
            if B[0] >= A[2] + MIN_CLEAR:
                break
            if a.net and a.net == b.net:
                continue
            if a.ref == b.ref and a.pin == b.pin:
                continue
            if A[1] < B[3] + MIN_CLEAR and B[1] < A[3] + MIN_CLEAR:
                n = len(a.poly)
                gap = min(seg_poly(a.poly[k], a.poly[(k + 1) % n], b.poly) for k in range(n))
                if gap < MIN_CLEAR - 1e-6:
                    out.append(('%s.%s' % (a.ref, a.pin), '%s.%s' % (b.ref, b.pin)))
    return out


def courtyard_overlaps(board):
    """Parts closer than their KiCad courtyards allow."""
    import packages
    boxes = []
    for p in board.placed:
        c = packages.court(p.part.footprint.split(':')[1])
        if c:
            a, b = M.rot_point(c[0], c[1], p.rot), M.rot_point(c[2], c[3], p.rot)
            boxes.append((min(a[0], b[0]) + p.cx, min(a[1], b[1]) + p.cy, max(a[0], b[0]) + p.cx, max(a[1], b[1]) + p.cy, p.ref))
    boxes.sort()
    out = []
    for i, a in enumerate(boxes):
        for b in boxes[i + 1:]:
            if b[0] >= a[2] - 1e-6:
                break
            if a[1] < b[3] - 1e-6 and b[1] < a[3] - 1e-6:
                out.append((a[4], b[4]))
    return out


def body_overlaps(board):
    """Parts whose bodies overlap in plan and in height."""
    boxes = []
    for p in board.placed:
        for o in p.objs:
            if o.lo is not None and o.hi[2] - o.lo[2] > 0.3:
                boxes.append((p.ref, o.lo, o.hi))
    boxes.sort(key=lambda t: t[1][0])
    out = set()
    for i, (ra, alo, ahi) in enumerate(boxes):
        for rb, blo, bhi in boxes[i + 1:]:
            if blo[0] >= ahi[0] - 0.05:
                break
            if ra == rb:
                continue
            if alo[1] < bhi[1] - 0.05 and blo[1] < ahi[1] - 0.05 and alo[2] < bhi[2] - 0.05 and blo[2] < ahi[2] - 0.05:
                out.add(tuple(sorted((ra, rb))))
    return sorted(out)


ERROR_KEYS = ('shorts', 'close', 'opens', 'planes', 'high', 'amps', 'pads', 'bodies', 'mechanics')


def report(board, route, found, out=print):
    s = route.stats()
    errors = sum(len(found[k]) for k in ERROR_KEYS) + len(route.failed)
    out('%-8s %3d parts  %3d of %3d connections  %3d vias  %6.0f mm of track   errors %d' % (
        board.name, len(board.placed), s['routed'], s['connections'], s['vias'], s['length'], errors))
    out('    shorts %d   clearance %d   high voltage %d   thin power %d   opens %d   plane faults %d   overlapping pads %d   overlapping bodies %d   mechanics %d   listed open %d' % (
        len(found['shorts']), len(found['close']), len(found['high']), len(found['amps']), len(found['opens']), len(found['planes']), len(found['pads']), len(found['bodies']),
        len(found['mechanics']), len(route.failed)))
    out('    smallest track-to-pad clearance %.2f mm   unconnected pads %d' % (found['smallest_pad_clearance'], found['unconnected_pads']))
    if board.hv:
        out('    smallest gap round high-voltage copper %.2f mm (rule %.1f)' % (found['smallest_high'], HIGH))
    for plane, info in sorted(found['plane_pieces'].items()):
        out('    plane %-6s %3d barrels land on it, in %d piece(s); %d antipads cut from it' % (plane, info['barrels'], info['pieces_used'], info['antipads']))
    for key in ERROR_KEYS:
        for item in found[key][:10]:
            out('    %s: %s' % (key, item))
    return errors


def main():
    import layouts as boards
    bad = 0
    for name in (sys.argv[1:] or list(boards.ORDER)):
        board = boards.build(name)
        route = R.load(board)
        bad += report(board, route, check(board, route))
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
