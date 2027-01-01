# -*- coding: utf-8 -*-
"""The two boards by name, and placement helpers both use."""
import os
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pcb_model as M  # noqa: E402
import packages  # noqa: E402,F401  (registers make_package)

ORDER = ['double', 'coldread']
FRONT, REAR = 6.0, 5.2                  # a screw terminal: pins to the board edge (1.4 mm more than its own front), pins to its back


def build(name):
    if name == 'double':
        import boards_double as B
    elif name == 'coldread':
        import boards_coldread as B
    else:
        raise SystemExit('no board ' + name)
    return B.layout()


def snap(v):
    return round(round(v / M.G) * M.G, 4)


class Placer(object):
    """Fixed places by reference, then everything else beside the pin it serves."""

    def __init__(self, board, d):
        self.board, self.d, self.fixed, self.lane = board, d, {}, 1.7
        self.by_ref = dict((p.ref, p) for p in d.parts)

    def at(self, ref, x, y, rot=0):
        self.fixed[ref] = (x, y, rot)

    def terminal(self, ref, x, edge):
        """A screw terminal with its wire side on an edge: 'top', 'bottom', 'left' or 'right'. x is the middle of the block along that edge."""
        pads = packages.copper_pads(self.by_ref[ref].footprint.split(':')[1])
        half = (len(pads) - 1) * 5.08 / 2.0
        b = self.board
        spot = {'bottom': (x - half, FRONT, 0), 'top': (x + half, b.height - FRONT, 180), 'left': (FRONT, x + half, 270), 'right': (b.width - FRONT, x - half, 90)}[edge]
        self.fixed[ref] = (snap(spot[0]), snap(spot[1]), spot[2])
        return self.fixed[ref]

    def finish(self, gap=0.5, clear=0.35):
        b = self.board
        for ref, (x, y, rot) in self.fixed.items():
            part = self.by_ref[ref]
            q = b.place(ref, part, M.make_package(part, ref in b.lit), x, y, rot, clear=clear)
            if 'SOP' in part.footprint or 'RPACK' in part.key:  # a free strip in front of fine-pitch pins, for their tracks
                x0, y0, x1, y1 = q.pad_box
                if 'SOP' in part.footprint and rot % 180 or 'RPACK' in part.key and rot % 180:
                    b.reserve(x0, y0 - self.lane, x1, y1 + self.lane)
                else:
                    b.reserve(x0 - self.lane, y0, x1 + self.lane, y1)
        rest = [p for p in self.d.parts if p.ref not in self.fixed and not p.ref.startswith('#')]
        M.auto_place(b, rest, b.lit, gap=gap)
        b.design.page = None


def pin_labels(board, ref, labels, size=1.0, off=None, edge='bottom'):
    """Names printed behind a terminal block, one per wire."""
    p = [q for q in board.placed if q.ref == ref][0]
    for pad, text in zip(p.pads, labels):
        x, y = pad.center
        d = REAR + 1.0 if off is None else off
        dx, dy, rot = {'bottom': (0, d, 90), 'top': (0, -d, 90), 'left': (d, 0, 0), 'right': (-d, 0, 0)}[edge]
        anchor = {'bottom': 'start', 'top': 'end', 'left': 'start', 'right': 'end'}[edge]
        board.silk_texts.append((x + dx, y + dy, text, size, rot, 800, anchor, 0.02))
