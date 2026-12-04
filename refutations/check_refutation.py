#!/usr/bin/env python3
"""Näisäger (prove a posted unit false): text check of a refutation file before you build or post it.

usage: check_refutation.py FILE.lean RECORD.json [--name THEOREM]
  FILE.lean    the refutation; its final theorem must be  theorem <THEOREM> : ¬ (<posted statement>) := ...
  RECORD.json  the desk's record of the posted unit (field statement, formal_statement or template)
  THEOREM      default PEqualNP.Outside.<file stem>, the name the hub expects once it mints the negation twin
Checks: statement is exactly the negation of the posted one (whitespace aside), no comments, none of
sorry / admit / bv_decide / native_decide / ofReduceBool, no global set_option (only `set_option ... in`).
Prints OK or BAD:<reasons>; exit 0 / 1. It does not build anything: build with gate/build-measure.sh and require
the three standard axioms [propext, Classical.choice, Quot.sound].

pnp-row-toolkit: GENERALISED from the builder's refutation verifier (it read the statement from a private
mirror and handled one row family; now record path and theorem name are arguments). The checks are unchanged.
"""
import json, re, sys
from pathlib import Path


def main(a):
    if len(a) < 2:
        print(__doc__); return 2
    f, rec = Path(a[0]), json.loads(Path(a[1]).read_text())
    rec = rec.get('gap', rec)
    name = a[a.index('--name') + 1] if '--name' in a else 'PEqualNP.Outside.' + f.stem
    st = rec.get('statement') or rec.get('formal_statement') or rec.get('template')
    if not st:
        print('BAD:no-statement-in-record'); return 1
    src = f.read_text(encoding='utf-8')
    N = lambda s: re.sub(r'\s+', '', s)
    m = re.search(r'theorem ' + re.escape(name) + r'\s*:\s*(.*?)\s*:=', src, re.S)
    bad = []
    if not m or N(m.group(1)) != '¬(' + N(st) + ')': bad.append('stmt')
    if '--' in src or '/-' in src: bad.append('comment')
    for k in ('sorry', 'admit', 'bv_decide', 'native_decide', 'ofReduceBool'):
        if k in src: bad.append(k)
    if [l for l in src.splitlines() if l.startswith('set_option') and not l.rstrip().endswith(' in')]: bad.append('global-set_option')
    print('OK' if not bad else 'BAD:' + ','.join(bad))
    return 0 if not bad else 1


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
