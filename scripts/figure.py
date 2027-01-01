# -*- coding: utf-8 -*-
"""Draws docs/img/sealed-light.svg and sealed-dark.svg from the raw sealed results.

    py -3.12 scripts/figure.py [raw.jsonl] [output folder]

One row per cylinder count, 100 % wide: how many of the sealed engines were identified
correctly, refused, left unfinished, or identified wrongly. The same numbers are in a table in
docs/failures.md.
"""
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAW = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, 'docs', 'results', 'sealed', 'sealed.jsonl')
OUT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, 'docs', 'img')
KINDS = [('correct', 'Correct'), ('refused', 'Refused'), ('unfinished', 'Never finished'), ('wrong', 'Wrong')]
# Checked for colour-blind separation in this order, on GitHub's own two page colours.
MODES = {
    'light': dict(ink='#1f2328', soft='#59636e', page='#ffffff', on='#ffffff', c=['#2a78d6', '#c67a00', '#7a5cc7', '#e34948']),
    'dark': dict(ink='#e6edf3', soft='#9198a1', page='#0d1117', on='#0d1117', c=['#3987e5', '#c98500', '#8f74d6', '#e66767']),
}
W, LEFT, RIGHT, TOP, ROW, BAR = 860, 130, 70, 78, 38, 22


def draw(rs, m):
    counts = sorted({r['n_cyl'] for r in rs})
    h = TOP + ROW * (len(counts) + 1) + 34
    span = W - LEFT - RIGHT
    o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d" font-family="Segoe UI, system-ui, sans-serif" role="img" aria-labelledby="t">' % (W, h),
         '<title id="t">Outcome of %d sealed simulated engines by number of cylinders</title>' % len(rs),
         '<text x="0" y="20" font-size="17" font-weight="600" fill="%s">What happened to %s sealed engines</text>' % (m['ink'], format(len(rs), ','))]
    x = 0
    for (key, words), c in zip(KINDS, m['c']):
        o.append('<rect x="%d" y="38" width="11" height="11" rx="2" fill="%s"/>' % (x, c))
        o.append('<text x="%d" y="48" font-size="13" fill="%s">%s</text>' % (x + 17, m['soft'], words))
        x += 34 + int(7.4 * len(words))
    rows = [('All', rs)] + [('%d cylinder%s' % (n, '' if n == 1 else 's'), [r for r in rs if r['n_cyl'] == n]) for n in counts]
    for i, (name, part) in enumerate(rows):
        y = TOP + i * ROW
        o.append('<text x="%d" y="%d" font-size="13" text-anchor="end" fill="%s"%s>%s</text>' % (LEFT - 14, y + 16, m['ink'], ' font-weight="600"' if i == 0 else '', name))
        x = float(LEFT)
        for (key, _), c in zip(KINDS, m['c']):
            k = sum(r['outcome'] == key for r in part)
            if not k:
                continue
            w = span * k / len(part)
            o.append('<rect x="%.1f" y="%d" width="%.1f" height="%d" rx="3" fill="%s"/>' % (x, y, max(w - 2, 1.5), BAR, c))
            if w > 26:
                o.append('<text x="%.1f" y="%d" font-size="12" text-anchor="middle" fill="%s" font-weight="600">%d</text>' % (x + w / 2 - 1, y + 15.5, m['on'], k))
            x += w
        o.append('<text x="%d" y="%d" font-size="12" fill="%s">of %d</text>' % (W - RIGHT + 8, y + 16, m['soft'], len(part)))
    o.append('<text x="0" y="%d" font-size="12" fill="%s">Simulated engines, generator never used in development, opened once. Each row is 100 %% wide.</text>' % (h - 8, m['soft']))
    return '\n'.join(o + ['</svg>', ''])


def main():
    if not os.path.exists(RAW):
        print('no sealed results yet')
        return 0
    with open(RAW, encoding='utf-8') as fh:
        rs = [json.loads(line) for line in fh if line.strip()]
    for name, m in MODES.items():
        with open(os.path.join(OUT, 'sealed-%s.svg' % name), 'w', encoding='utf-8', newline='\n') as fh:
            fh.write(draw(rs, m))
    print('drew %d engines' % len(rs))
    return 0


if __name__ == '__main__':
    sys.exit(main())
