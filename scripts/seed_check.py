# -*- coding: utf-8 -*-
"""Checks that the seed of the sealed run is the one promised in the repo's first commit.

    python3 scripts/seed_check.py

Hashes the seed written in docs/results/sealed/OPENED and compares it with docs/sealed-seed.sha256.
"""
import hashlib
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def main():
    with open(os.path.join(ROOT, 'docs', 'results', 'sealed', 'OPENED'), encoding='utf-8') as fh:
        found = re.search(r'^seed ([0-9a-f]{64})\s*$', fh.read(), re.M)
    if not found:
        print('no seed in OPENED')
        return 1
    with open(os.path.join(ROOT, 'docs', 'sealed-seed.sha256'), encoding='utf-8') as fh:
        want = fh.read().strip()
    got = hashlib.sha256(found.group(1).encode()).hexdigest()
    print('promised ' + want)
    print('opened   ' + got)
    print('match' if got == want else 'DIFFERENT: this is not the promised seed')
    return 0 if got == want else 1


if __name__ == '__main__':
    sys.exit(main())
