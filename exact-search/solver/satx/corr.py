import sys
import os
import json
import subprocess
import argparse
from multiprocessing import Pool

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import satx

EX = None


def search_k(r, q, hexs, kind):
    p = subprocess.run([EX, 'gcr' if kind == 'c' else 'gmr', str(r), str(q), hexs, '600', '0'], capture_output=True, text=True, env=dict(os.environ, UBLIM='0'))
    f = p.stdout.split('\t')
    return int(f[6]) if f[4] == 'exact' else None


def one(t):
    r, q, hexs, ref = t
    g = satx.Grid(r, q, hexs)
    out = dict(r=r, q=q, hex=hexs)
    for kind in 'cm':
        if ref is None:
            exp = ('=', 0 if g.trivial() else search_k(r, q, hexs, kind))
        else:
            exp = ref[kind]
        out['ref_' + kind] = exp
        for enc in 'ab':
            d = satx.minsize(g, kind, enc)
            out['%s_%s' % (enc, kind)] = d['k']
    def fits(val, rel):
        return val == rel[1] if rel[0] == '=' else val <= rel[1] if rel[0] == '<=' else val >= rel[1]
    out['ok'] = all(fits(out['%s_%s' % (e, k)], out['ref_' + k]) for e in 'ab' for k in 'cm')
    return out


def main():
    global EX
    ap = argparse.ArgumentParser()
    ap.add_argument('--exact', required=True)
    ap.add_argument('--s4', required=True)
    ap.add_argument('--only', default='')
    ap.add_argument('out')
    a = ap.parse_args()
    EX = a.exact
    only = set(a.only.split(',')) if a.only else None
    tasks = [(3, 3, '%x' % t, None) for t in range(512)]
    for line in open(a.s4):
        f = line.rstrip('\n').split('\t')
        rows = f[1].split('/')
        t = 0
        for u, row in enumerate(rows):
            for v, ch in enumerate(row):
                if ch == '1':
                    t |= 1 << (u * 4 + v)
        ref = {}
        for fld in f[4:6]:
            kind = fld[0]
            rel = '<=' if '<=' in fld else '>=' if '>=' in fld else '='
            ref[kind] = (rel, int(fld.split(rel)[1]))
        tasks.append((4, 4, '%x' % t, ref))
    if only:
        tasks = [t for t in tasks if '%dx%d:%s' % (t[0], t[1], t[2]) in only]
    bad = 0
    with Pool(20) as pool, open(a.out, 'w') as fo:
        for d in pool.imap_unordered(one, tasks, chunksize=4):
            fo.write(json.dumps(d) + '\n')
            if not d['ok']:
                bad += 1
                print('MISMATCH', d, flush=True)
    print('tasks', len(tasks), 'mismatches', bad)


if __name__ == '__main__':
    main()

