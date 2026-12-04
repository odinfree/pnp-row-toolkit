import sys
import json
import math
from collections import defaultdict


def lv_map_search(d):
    return {l['k']: (l['res'], l['secs']) for l in d['search']['levels']}


def lv_map_sat(s):
    return {l['k']: (l['res'], l['build'] + l['solve']) for l in s['levels']}


def search_min(d):
    for l in d['search']['levels']:
        if l['res'] == 'SAT':
            return l['k']
    return None


def sat_min(s):
    return s['k'] if s['status'] == 'exact' else None


def gmean(xs):
    xs = [x for x in xs if x > 0]
    return math.exp(sum(math.log(x) for x in xs) / len(xs)) if xs else float('nan')


def main():
    rows = [json.loads(line) for line in open(sys.argv[1])]
    corr = [json.loads(line) for line in open(sys.argv[2])] if len(sys.argv) > 2 else []
    out = []
    w = out.append
    conflicts = []
    agree = 0
    ratios = defaultdict(list)
    per_k = defaultdict(list)
    w('| set | grid | kind | k (search) | k (SAT b) | k (SAT a) | deepest UNSAT level | search s | SAT b s | SAT a s | b speed-up |')
    w('|---|---|---|---|---|---|---|---|---|---|---|')
    order = sorted(rows, key=lambda d: (d['set'], d['kind'], str(d.get('flip_k', '')), d['hex']))
    for d in order:
        sm = lv_map_search(d)
        km = search_min(d)
        cells = {}
        for enc in d['encs']:
            s = d['sat_' + enc]
            mm = lv_map_sat(s)
            for k, (res, t) in mm.items():
                if k in sm and res in ('SAT', 'UNSAT') and sm[k][0] in ('SAT', 'UNSAT'):
                    if res != sm[k][0]:
                        conflicts.append((d['hex'], d['kind'], enc, k, res, sm[k][0]))
                    else:
                        agree += 1
            cells[enc] = (s, mm)
        both_unsat = [k for k in sm if sm[k][0] == 'UNSAT' and k in cells['b'][1] and cells['b'][1][k][0] == 'UNSAT']
        deep = max(both_unsat) if both_unsat else None
        sec_s = sm[deep][1] if deep is not None else None
        sec = {enc: (cells[enc][1][deep][1] if deep is not None and deep in cells[enc][1] and cells[enc][1][deep][0] == 'UNSAT' else None) for enc in cells}
        sp = None
        if deep is not None and sec.get('b'):
            sp = max(sec_s, 0.005) / sec['b']
            ratios[(d['set'], d['kind'])].append(sp)
            per_k[(d['kind'], deep)].append((sec_s, sec['b']))
        for k in sm:
            if sm[k][0] == 'TIMEOUT':
                pass

        def kstr(km_, s=None):
            if s is None:
                return str(km_) if km_ is not None else '>=%d' % max(sm) if sm else '?'
            return str(s['k'])

        f = lambda x: '-' if x is None else ('%.2f' % x)
        w('| %s | %s | %s | %s | %s | %s | %s | %s | %s | %s | %s |' % (
            d['set'], d['hex'], d['kind'], kstr(km), kstr(None, cells['b'][0]),
            kstr(None, cells['a'][0]) if 'a' in cells else '-', '-' if deep is None else deep,
            f(sec_s), f(sec.get('b')), f(sec.get('a')), '-' if sp is None else ('%.3gx' % sp)))
    w('')
    w('Level-by-level agreement (both decided the same level): %d levels agree, %d conflicts.' % (agree, len(conflicts)))
    for c in conflicts:
        w('CONFLICT %s' % (c,))
    w('')
    w('Speed-up of SAT (encoding b) over the search on the deepest level both refuted (search time / SAT time; < 1 means SAT is slower):')
    for key, xs in sorted(ratios.items()):
        w('- %s %s: %d grids, geometric mean %.3gx, best %.3gx, worst %.3gx' % (key[0], key[1], len(xs), gmean(xs), max(xs), min(xs)))
    w('')
    w('By kind and level (deepest refuted level): grids, median search s, median SAT b s')
    for key in sorted(per_k):
        v = per_k[key]
        a = sorted(x[0] for x in v)
        b = sorted(x[1] for x in v)
        w('- %s k=%d: %d, %.2f, %.2f' % (key[0], key[1], len(v), a[len(a) // 2], b[len(b) // 2]))
    if corr:
        bad = [c for c in corr if not c['ok']]
        n3 = sum(1 for c in corr if c['r'] == 3)
        n4 = sum(1 for c in corr if c['r'] == 4)
        w('')
        w('Correctness: %d 3x3 grids (all 512, vs search) and %d 4x4 classes (vs data/exact/s4x4.tsv), both kinds, both encodings: %d mismatches.' % (n3, n4, len(bad)))
    print('\n'.join(out))


if __name__ == '__main__':
    main()

