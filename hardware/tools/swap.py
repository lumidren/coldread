# -*- coding: utf-8 -*-
"""Swaps what may be swapped, to shorten the wiring before the router starts.

Many pins are equal to each other: the outputs of a shift register, the four comparators in a package, the channels of
an analogue switch, a digital pin of a module. Which one carries which signal is a line in a firmware table. Once
the parts have their places, this exchanges the nets of equal pins while that makes the nets shorter.

A group is a list of items. An item is a tuple of (ref, pin) that must move together, for instance the two inputs
and the output of one comparator. All items of a group have the same length. The search is simulated annealing with a
fixed seed, so a board comes out the same every time.
"""
import math


class Rand(object):
    def __init__(self, seed):
        self.s = seed & 0xffffffff or 1

    def next(self):
        self.s ^= (self.s << 13) & 0xffffffff
        self.s ^= self.s >> 17
        self.s ^= (self.s << 5) & 0xffffffff
        return self.s

    def below(self, n):
        return self.next() % n

    def unit(self):
        return self.next() / 4294967296.0


def optimise(board, groups, rails, seed=7, moves=120000, hot=12.0):
    pads = {}
    for p in board.placed:
        for pad in p.pads:
            pads.setdefault((p.ref, pad.pin), []).append(pad)
    parts = dict((p.ref, p.part) for p in board.placed)
    where = {}                                  # net -> {(ref, pin): centre}
    for key, ps in pads.items():
        net = parts[key[0]].nets.get(key[1])
        if net and net != 'NC' and net not in rails:
            where.setdefault(net, {})[key] = ps[0].center

    def size(net):
        """Length of a net: the sum of each pad's distance to the net's middle, which rewards pulling stragglers in."""
        pts = list(where.get(net, {}).values())
        if len(pts) < 2:
            return 0.0
        if len(pts) == 2:
            return abs(pts[0][0] - pts[1][0]) + abs(pts[0][1] - pts[1][1])
        xs, ys = sorted(p[0] for p in pts), sorted(p[1] for p in pts)
        mx, my = xs[len(xs) // 2], ys[len(ys) // 2]
        return sum(abs(x - mx) + abs(y - my) for x, y in pts)

    def net_of(key):
        return parts[key[0]].nets.get(key[1])

    def put(key, net):
        old = net_of(key)
        if old in where:
            where[old].pop(key, None)
        parts[key[0]].nets[key[1]] = net
        if net and net != 'NC' and net not in rails:
            where.setdefault(net, {})[key] = pads[key][0].center
    groups = [[tuple((r, str(p)) for r, p in item) for item in g] for g in groups if len(g) > 1]
    total = sum(len(g) for g in groups)
    weights = []
    for g in groups:
        weights += [g] * max(1, int(40.0 * len(g) / total))
    rnd = Rand(seed)
    before = sum(size(n) for n in where)
    for step in range(moves):
        t = hot * (1.0 - step / float(moves)) ** 2 + 0.01
        g = weights[rnd.below(len(weights))]
        i, j = rnd.below(len(g)), rnd.below(len(g))
        if i == j:
            continue
        a, b = [net_of(k) for k in g[i]], [net_of(k) for k in g[j]]
        if a == b:
            continue
        nets = set(n for n in a + b if n in where)
        cost = sum(size(n) for n in nets)
        for k, n in zip(g[i], b):
            put(k, n)
        for k, n in zip(g[j], a):
            put(k, n)
        delta = sum(size(n) for n in nets) - cost
        if delta > 0 and rnd.unit() >= math.exp(-delta / t):
            for k, n in zip(g[i], a):
                put(k, n)
            for k, n in zip(g[j], b):
                put(k, n)
    for p in board.placed:
        for pad in p.pads:
            net = p.part.nets.get(pad.pin)
            pad.net = None if net == 'NC' else net
    return before, sum(size(n) for n in where)
