import sys, json, collections, statistics as st
rows = json.load(open(sys.argv[1])); title = sys.argv[2]
P = print
def pct(a, b): return '%d/%d (%.0f%%)' % (a, b, 100.0 * a / b) if b else '0/0'
P('### ' + title)
for kind in 'cm':
    R = [r for r in rows if r['kind'] == kind]
    clean = [r for r in R if r['stA'] == 'complete' and r['stB'] == 'complete']
    P('\n#### kind %s (%s); pairs %d, both sides complete enumerations: %d' % (kind, 'with NOT' if kind == 'c' else 'monotone', len(R), len(clean)))
    grids = {}
    for r in R: grids[r['A']] = (r['nA'], r['dsA'], r['coreA'], r['kA'], r['stA'])
    nA = [v[0] for v in grids.values()]
    P('- #minimal NF circuits per grid: median %s, max %d, unique (1 circuit): %s; distinct node sets median %s' % (st.median(nA), max(nA), pct(sum(x == 1 for x in nA), len(nA)), st.median([v[1] for v in grids.values()])))
    P('- core (nodes in all minimal circuits) size: median %s; core = output only: %s' % (st.median([v[2] for v in grids.values()]), pct(sum(v[2] <= 1 for v in grids.values()), len(grids))))
    for add in (True, False):
        S = [r for r in clean if r['add'] == add]
        if not S: continue
        P('\n  %s a 1 (%d flips):' % ('ADDING' if add else 'REMOVING', len(S)))
        dk = collections.Counter(r['kB'] - r['kA'] for r in S)
        P('  - dk = k(A\')-k(A): %s' % dict(sorted(dk.items())))
        P('  - edit cost (gates of best A\' circuit not in A circuit): %s' % dict(sorted(collections.Counter(r['edit'] for r in S).items())))
        P('  - extension: some min circuit of A is contained in some min circuit of A\': %s; new gates then: %s' % (pct(sum(r['ext_ab'] for r in S), len(S)), dict(sorted(collections.Counter(r['ext_ab_new'] for r in S if r['ext_ab']).items()))))
        P('  - reverse containment (A\' circuit inside A circuit): %s' % pct(sum(r['ext_ba'] for r in S), len(S)))
        P('  - core: core(A) and core(A\') share a non-output node: %s; core(A) xor cell meets core(A\'): %s' % (pct(sum(r['core_shared'] > 0 for r in S), len(S)), pct(sum(r['core_pert'] > 0 for r in S), len(S))))
        rc = collections.Counter(r['rw_cost'] for r in S)
        P('  - smallest rewrite cost (new + deleted nodes + rewired operands): %s; mean %.2f' % (dict(sorted(rc.items())), st.mean(r['rw_cost'] for r in S)))
        P('  - rewrite cost <= 2: %s, <= 3: %s, >= 5 ("global"): %s' % (pct(sum(r['rw_cost'] <= 2 for r in S), len(S)), pct(sum(r['rw_cost'] <= 3 for r in S), len(S)), pct(sum(r['rw_cost'] >= 5 for r in S), len(S))))
        P('  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean %.2f' % st.mean(r['rw_stats']['pert'] for r in S))
        sig = collections.Counter(' ; '.join(r['rw_sig']) for r in S)
        P('  - top rewrite signatures (%d distinct):' % len(sig))
        for s, c in sig.most_common(10): P('      %5d  %s' % (c, s))
        if kind == 'c':
            P('  - min #NOT changes: %s' % dict(sorted(collections.Counter(r['notB'][0] - r['notA'][0] for r in S).items())))
            P('  - some min circuit of A and of A\' have the same set of NOTed functions: %s' % pct(sum(r['notset_same'] for r in S), len(S)))
        # features
        byf = collections.defaultdict(list)
        for r in S: byf[(r['row'], r['col'])].append(r)
        byd = collections.defaultdict(list)
        for r in S: byd[r['dr'] + r['dc']].append(r)
        P('  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate')
        for f, L in sorted(byd.items()):
            P('      %+d %5d  dk %.2f  rw %.2f  ext %.2f' % (f, len(L), st.mean(r['kB'] - r['kA'] for r in L), st.mean(r['rw_cost'] for r in L), st.mean(r['ext_ab'] for r in L)))
        P('  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate')
        for f, L in sorted(byf.items(), key=lambda x: -len(x[1])):
            P('      %-14s %5d  dk %.2f  rw %.2f  ext %.2f' % ('%s/%s' % f, len(L), st.mean(r['kB'] - r['kA'] for r in L), st.mean(r['rw_cost'] for r in L), st.mean(r['ext_ab'] for r in L)))
