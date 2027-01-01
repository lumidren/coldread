# -*- coding: utf-8 -*-
"""Breaks a good board on purpose, one way at a time, and expects the checks to notice. A check that cannot fail proves nothing.

    python3 hardware/tools/selftest.py [board]
"""
import copy
import math
import sys

sys.dont_write_bytecode = True
import design as D
import kit
import layouts
import pcb_check as C
import pcb_route as R


def main():
    name = (sys.argv[1:] or ['double'])[0]
    board = layouts.build(name)
    d = board.design
    good = R.load(board)
    bad = 0

    def expect(what, key, route):
        nonlocal bad
        found = C.check(board, route)
        ok = bool(found[key])
        bad += not ok
        print('%s  %-52s %s' % ('noticed' if ok else 'MISSED ', what, str(found[key][0])[:90] if ok else ''), flush=True)
    if any(C.check(board, good)[k] for k in C.ERROR_KEYS):
        print('the board is not clean to begin with')
        return 1
    signals = [k for k, t in enumerate(good.tracks) if t[3] not in board.rails and t[3] not in board.hv and t[0] == 0 and math.dist(t[1][0], t[1][-1]) > 4]
    # 1. a track taken away
    r = copy.deepcopy(good)
    del r.tracks[signals[len(signals) // 2]]
    expect('a track removed', 'opens', r)
    # 2. a track given to another net
    r = copy.deepcopy(good)
    a, b = signals[3], signals[-3]
    r.tracks.append((0, r.tracks[a][1], 0.2, r.tracks[b][3]))
    expect('two nets on the same copper', 'shorts', r)
    # 3. a track laid 0.1 mm from a pad
    r = copy.deepcopy(good)
    pad = [p for p in board.pads() if p.net and p.net not in board.rails and not p.th][40]
    y = max(q[1] for q in pad.poly) + 0.1 + 0.1
    r.tracks.append((0, [(pad.center[0] - 0.3, y), (pad.center[0] + 0.3, y)], 0.2, good.tracks[signals[0]][3] if good.tracks[signals[0]][3] != pad.net else good.tracks[signals[1]][3]))
    expect('a track 0.10 mm from a pad', 'close', r)
    # 4. low-voltage copper 0.6 mm from a high-voltage track
    r = copy.deepcopy(good)
    hv = [t for t in good.tracks if t[3] in board.hv][0]
    x, y = hv[1][0][0] + hv[2] / 2.0 + 0.6 + 0.1, (hv[1][0][1] + hv[1][-1][1]) / 2.0
    r.tracks.append((hv[0], [(x, y - 1), (x, y + 1)], 0.2, 'GND'))
    expect('ground 0.6 mm from a 400 V track', 'high', r)
    # 5. a wall of vias that cuts a plane in two
    r = copy.deepcopy(good)
    other = good.tracks[signals[0]][3]
    r.vias += [(round(0.4 * i, 2), round(board.height / 2.0 / 0.2) * 0.2, other) for i in range(2, int(board.width / 0.4) - 1)]
    expect('a row of vias across the board', 'planes', r)
    # 6. a power track drawn thin
    if getattr(board, 'power', None):
        r = copy.deepcopy(good)
        what, net = board.power[0][:2]
        r.tracks = [(l, pts, 0.2 if n == net else w, n) for l, pts, w, n in r.tracks]
        expect('thin copper on: ' + what, 'amps', r)
    # 7. each netlist guarantee, with one pin moved to the wrong net
    for text, test in d.claims:
        saved = dict((p.ref, dict(p.nets)) for p in d.parts)
        broke = None
        for p in D.real(d):
            for pin in list(p.nets):
                keep = p.nets[pin]
                for wrong in ('+5V', 'GND', kit.NC, 'GATE_ON', 'CMD1', 'SAFE1'):
                    if wrong == keep:
                        continue
                    p.nets[pin] = wrong
                    try:
                        held = test(d)
                    except (KeyError, IndexError, StopIteration):
                        held = False
                    p.nets[pin] = keep
                    if not held:
                        broke = '%s pin %s moved from %s to %s' % (p.ref, pin, keep, wrong)
                        break
                if broke:
                    break
            if broke:
                break
        bad += broke is None
        print('%s  %-52s %s' % ('noticed' if broke else 'MISSED ', text[:52], broke or ''), flush=True)
        for p in d.parts:
            p.nets = saved[p.ref]
    print('every break was noticed' if not bad else '%d BREAKS WERE MISSED' % bad)
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
