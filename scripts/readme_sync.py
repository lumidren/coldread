# -*- coding: utf-8 -*-
"""Fills every number in the README and the docs from the result files.

    py -3.12 scripts/readme_sync.py            rewrite the numbers in place
    py -3.12 scripts/readme_sync.py --check    fail if any number on a page differs from its file

A number on a page is written as

    <!--n:FILE:PATH:FORMAT-->value<!--/n-->

FILE is a file in docs/results without ".json". PATH is a dotted path into it.
FORMAT is one of:
    d      whole number            1      one decimal         2      two decimals
    pct    share as a percentage   pct1   percentage, one decimal
    3      three decimals      s      text as it is

So no number is typed by hand: change the bench, run it, run this.
"""
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RESULTS = os.path.join(ROOT, 'docs', 'results')
PAGES = ['README.md'] + sorted(
    os.path.join('docs', f) for f in os.listdir(os.path.join(ROOT, 'docs')) if f.endswith('.md')
)
TOKEN = re.compile(r'<!--n:([A-Za-z0-9_\-]+):([A-Za-z0-9_.\-]+):([a-z0-9]+)-->(.*?)<!--/n-->', re.S)
_cache = {}


def load(name):
    if name not in _cache:
        path = os.path.join(RESULTS, 'sealed' if name == 'sealed' else '', name + '.json')
        with open(path, encoding='utf-8') as fh:
            _cache[name] = json.load(fh)
    return _cache[name]


def lookup(name, path):
    node = load(name)
    for part in path.split('.'):
        if isinstance(node, list):
            node = node[int(part)]
        else:
            node = node[part]
    return node


def fmt(value, how):
    if value is None:
        return 'n/a'
    if how == 's':
        return str(value)
    x = float(value)
    if how == 'd':
        return '{:,}'.format(int(round(x)))
    if how == '1':
        return '{:.1f}'.format(x)
    if how == '2':
        return '{:.2f}'.format(x)
    if how == '3':
        return '{:.3f}'.format(x)
    if how == 'pct':
        return '{:.0f} %'.format(100.0 * x)
    if how == 'pct1':
        return '{:.1f} %'.format(100.0 * x)
    raise ValueError('unknown format ' + how)


def main():
    check = '--check' in sys.argv
    stale = []
    missing = []
    total = 0
    for rel in PAGES:
        path = os.path.join(ROOT, rel)
        if not os.path.exists(path):
            continue
        with open(path, encoding='utf-8') as fh:
            text = fh.read()

        def repl(m):
            nonlocal total
            total += 1
            name, dotted, how, old = m.group(1), m.group(2), m.group(3), m.group(4)
            try:
                new = fmt(lookup(name, dotted), how)
            except (OSError, KeyError, IndexError, ValueError) as err:
                missing.append('%s: %s:%s (%s)' % (rel, name, dotted, err.__class__.__name__))
                new = 'pending'
            if new != old:
                stale.append('%s: %s:%s is "%s", file says "%s"' % (rel, name, dotted, old, new))
            return '<!--n:%s:%s:%s-->%s<!--/n-->' % (name, dotted, how, new)

        out = TOKEN.sub(repl, text)
        if not check and out != text:
            with open(path, 'w', encoding='utf-8', newline='\n') as fh:
                fh.write(out)
    for line in missing:
        print('no result yet: ' + line)
    if check:
        for line in stale:
            print('stale: ' + line)
        print('%d numbers checked, %d stale, %d without a result file' % (total, len(stale), len(missing)))
        return 1 if stale else 0
    print('%d numbers filled, %d changed, %d without a result file' % (total, len(stale), len(missing)))
    return 0


if __name__ == '__main__':
    sys.exit(main())
