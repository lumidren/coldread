# -*- coding: utf-8 -*-
"""Finds which chip of equal size should sit in which seat of the COLDREAD logic rows, and prints the list for boards_coldread.SEATS.

    python3 hardware/tools/seats.py [rounds]

It swaps chips while that makes the wiring shorter, then lets swap.py exchange equal pins, and repeats.
"""
import math
import sys

sys.dont_write_bytecode = True
import boards_coldread as B
import swap


def main():
    rounds = int((sys.argv[1:] or [3])[0])
    board = B.layout()
    d = board.design
    r = d.roles
    chips = dict((k + str(i + 1), ref) for k in ('mux', 'adc_t', 'adc_s', 'dacs', 'regs', 'scan', 'safe', 'see') for i, ref in enumerate(r[k]))
    chips['dec1'] = r['dec']
    placed = dict((p.ref, p) for p in board.placed)
    seat = [chips[w] for w in B.SEATS]
    spot = [(placed[x].cx, placed[x].cy) for x in seat]
    planes = set(board.planes) | {'BATT'}
    for turn in range(rounds):
        where = {}
        for p in board.placed:
            for q in p.pads:
                if q.net and q.net not in planes:
                    where.setdefault(q.net, {})[(p.ref, q.pin)] = q.center
        offset = dict((x, [(q.pin, q.net, q.center[0] - placed[x].cx, q.center[1] - placed[x].cy) for q in placed[x].pads if q.net in where]) for x in seat)

        def size(net):
            pts = list(where[net].values())
            xs, ys = sorted(p[0] for p in pts), sorted(p[1] for p in pts)
            mx, my = xs[len(xs) // 2], ys[len(ys) // 2]
            return sum(abs(x - mx) + abs(y - my) for x, y in pts)

        def put(x, k):
            for pin, net, dx, dy in offset[x]:
                where[net][(x, pin)] = (spot[k][0] + dx, spot[k][1] + dy)
        rnd = swap.Rand(11 + turn)
        cost = {n: size(n) for n in where}
        start = sum(cost.values())
        moves = 40000
        for step in range(moves):
            t = 60.0 * (1.0 - step / moves) ** 2 / (turn + 1) + 0.05
            i, j = rnd.below(len(seat)), rnd.below(len(seat))
            if i == j:
                continue
            a, b = seat[i], seat[j]
            nets = set(x[1] for x in offset[a]) | set(x[1] for x in offset[b])
            put(a, j), put(b, i)
            new = {n: size(n) for n in nets}
            delta = sum(new.values()) - sum(cost[n] for n in nets)
            if delta <= 0 or rnd.unit() < math.exp(-delta / t):
                cost.update(new)
                seat[i], seat[j] = b, a
            else:
                put(a, i), put(b, j)
        back = dict((ref, w) for w, ref in chips.items())
        B.SEATS[:] = [back[x] for x in seat]
        print('round %d: %.0f to %.0f mm' % (turn + 1, start, sum(cost.values())), flush=True)
        for k, x in enumerate(seat):
            p = placed[x]
            dx, dy = spot[k][0] - p.cx, spot[k][1] - p.cy
            p.cx, p.cy = spot[k]
            for q in p.pads:
                q.center = (q.center[0] + dx, q.center[1] + dy)
        print('   pins: %.0f to %.0f mm' % swap.optimise(board, B.swaps(d), board.rails, moves=300000), flush=True)
    print(' '.join(B.SEATS))


if __name__ == '__main__':
    main()
