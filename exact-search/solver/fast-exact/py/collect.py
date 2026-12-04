#!/usr/bin/env python3
"""Summarise and re-verify pipeline output.
usage: collect.py OUTDIR [--classes shape=file ...]
Reads every OUTDIR/*.jsonl, re-checks every certificate circuit on all cells (independently of the driver),
prints per shape: classes done / expected, status counts, settled fraction, time per class, open list.
Writes OUTDIR/open_<shape>.txt and OUTDIR/summary.json."""
import glob, json, os, sys, statistics
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import circ


def main():
    od = sys.argv[1]
    expect = {}
    for a in sys.argv[2:]:
        if '=' in a:
            sh, f = a.split('=', 1)
            expect[sh] = set(l.split()[0] for l in open(f) if l.strip())
    recs = {}
    for fn in sorted(glob.glob(os.path.join(od, '*.jsonl'))):
        for l in open(fn):
            try: d = json.loads(l)
            except Exception: continue
            recs[(d['shape'], d['hex'])] = d
    summ = {}
    for sh in sorted(set(k[0] for k in recs) | set(expect)):
        r, q = map(int, sh.split('x'))
        R = [d for (s, _), d in recs.items() if s == sh]
        st = {}; bad = []; opens = []
        for d in R:
            s = d['status']; st[s] = st.get(s, 0) + 1
            if s == 'open':
                opens.append(d); continue
            ok, n = circ.check(d['m_circuit'], r, q, int(d['hex'], 16))
            thr = 2 * (r + q) - 5
            if not ok or n != d['m_ub']: bad.append(d['hex']); continue
            if s == 'settled-by-ub' and n > thr: bad.append(d['hex'])
            if s == 'settled-by-c_lb' and not (d.get('c_lb') and n <= d['c_lb'] + r + q - 5): bad.append(d['hex'])
        core = [d['core_s'] for d in R]
        miss = len(expect[sh] - set(d['hex'] for d in R)) if sh in expect else None
        info = {'done': len(R), 'missing': miss, 'status': st, 'certificate_failures': bad,
                'settled_fraction': (len(R) - st.get('open', 0)) / len(R) if R else None,
                'core_s_mean': statistics.mean(core) if core else None,
                'core_s_median': statistics.median(core) if core else None,
                'core_s_max': max(core) if core else None,
                'core_h_total': sum(core) / 3600 if core else 0}
        summ[sh] = info
        print('== %s: %d classes done%s' % (sh, len(R), '' if miss is None else ', %d missing' % miss))
        print('   status: %s' % st)
        if R:
            print('   settled: %.2f %%   certificate failures: %d' % (100 * info['settled_fraction'], len(bad)))
            print('   core-s per class: mean %.1f median %.1f max %.1f; total %.2f core-hours' %
                  (info['core_s_mean'], info['core_s_median'], info['core_s_max'], info['core_h_total']))
        if opens:
            with open(os.path.join(od, 'open_%s.txt' % sh), 'w') as f:
                for d in sorted(opens, key=lambda d: d['m_ub']):
                    f.write('%s\tm_ub=%s\tc_lb=%s\tc_ub=%s\tones=%d\n' % (d['hex'], d['m_ub'], d.get('c_lb'), d.get('c_ub'), d['ones']))
            sus = [d for d in opens if d.get('c_ub') is not None and d['m_ub'] - d['c_ub'] > r + q - 5]
            sus += [d for d in opens if d.get('c_exact') is not None and d not in sus]
            print('   open: %d (list in open_%s.txt); m_ub histogram %s' % (len(opens), sh,
                  dict(sorted(((m, sum(1 for d in opens if d['m_ub'] == m)) for m in set(d['m_ub'] for d in opens))))))
            if sus:
                print('   SUSPECTS (m_UB - c_UB > r+q-5 or c known exactly <= r+q): %s' % [d['hex'] for d in sus])
    json.dump(summ, open(os.path.join(od, 'summary.json'), 'w'), indent=1)


if __name__ == '__main__':
    main()
