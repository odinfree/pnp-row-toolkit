#!/usr/bin/env python3
"""Expand a list of base grids (hex, bit u*n+v = cell (u,v)) into the list of canonical classes
needed for all single-cell flips. Usage: prepare.py N base.txt > classes.txt   (pure Python 3)"""
import sys
from itertools import permutations
def canon(n, g):
    best = None
    for tr in (0, 1):
        for cp in permutations(range(n)):
            rows = []
            for u in range(n):
                r = 0
                for j in range(n):
                    a, b = (u, cp[j]) if not tr else (cp[j], u)
                    if g >> (a * n + b) & 1: r |= 1 << j
                rows.append(r)
            rows.sort(); h = 0
            for i, r in enumerate(rows): h |= r << (i * n)
            if best is None or h < best: best = h
    return best
n = int(sys.argv[1]); seen = {}
for l in open(sys.argv[2]):
    if not l.strip() or l.startswith('#'): continue
    g = int(l.split()[0], 16)
    for c in [None] + list(range(n * n)):
        h = canon(n, g if c is None else g ^ (1 << c))
        if h not in seen: seen[h] = 'base' if c is None else 'flip'
        elif c is None: seen[h] = 'base'
# bases first (most useful if the run is cut short)
for h in sorted(seen, key=lambda h: (seen[h] != 'base', h)): print('%x\t%s' % (h, seen[h]))
