"""Flip analysis. usage: an.py N results.jsonl[,more] out_prefix [--all]"""
import sys, json, collections, itertools
import numpy as np
from fl import *

def load(files):
    R = {}
    for fn in files.split(','):
        for l in open(fn):
            d = json.loads(l); R[(int(d['grid'], 16), d['kind'])] = d
    return R

class Grids:
    def __init__(self, n, R):
        self.n = n; self.R = R; self.cache = {}; self.inp = inputs(n)
    def get(self, g, kind):
        """circuits of actual grid g: dict with k (int or None), status, circs: list of NF dicts"""
        ck = (g, kind)
        if ck in self.cache: return self.cache[ck]
        n = self.n
        rep, cm = canon(n, g)
        d = self.R.get((rep, kind))
        if d is None or d['k'] is None or str(d['k']).startswith('>'):
            res = dict(k=None, status=d['status'] if d else 'missing', circs=[])
            self.cache[ck] = res; return res
        nb = (n * n + 7) // 8
        luts = []
        for b in range(nb):
            lut = [0] * 256
            for val in range(256):
                r = 0
                for i in range(8):
                    rc = b * 8 + i
                    if val >> i & 1 and rc < n * n:
                        # rep cell rc -> actual cells c with cm[c]==rc
                        pass
                lut[val] = r
            luts.append(lut)
        inv = [0] * (n * n)
        for c, rc in enumerate(cm): inv[rc] = c
        for b in range(nb):
            for val in range(256):
                r = 0
                for i in range(8):
                    rc = b * 8 + i
                    if rc < n * n and val >> i & 1: r |= 1 << inv[rc]
                luts[b][val] = r
        def mp(t):
            r = 0; b = 0
            while t:
                r |= luts[b][t & 255]; t >>= 8; b += 1
            return r
        tm = {}
        def M(t):
            if t not in tm: tm[t] = mp(t)
            return tm[t]
        circs = []
        for s in d['circs']:
            gs = parse(n, s); nf, out = normal(n, gs)
            nf2 = {M(t): (op, frozenset(M(a) for a in args)) for t, (op, args) in nf.items()}
            circs.append(nf2)
        if int(d['k']) == 0: circs = [{}]
        for c in circs[:3] + circs[-2:]:
            if c: assert g in c, 'output missing'
        res = dict(k=int(d['k']), status=d['status'], circs=circs)
        self.cache[ck] = res; return res

def cost(nf):
    return sum(len(a) - 1 if op < 2 else 1 for op, a in nf.values())

def nots(n, nf, inp):
    """list of (operand is input?) per NOT gate"""
    return [ (next(iter(a)) in inp) for t, (op, a) in nf.items() if op == 2]

def setmat(sets, idx):
    M = np.zeros((len(sets), len(idx)), dtype=np.int16)
    for i, s in enumerate(sets):
        for t in s: M[i, idx[t]] = 1
    return M

def diff(nfA, nfB, e, inpset, n, u, v):
    """structural rewrite from circuit A (nfA) to circuit B (nfB) for flipped cell bit e.
    returns (cost, signature list, stats)"""
    SA = set(nfA); used = set(); src = {}
    for t in nfB:
        if t in SA: src[t] = t; used.add(t)
    for t in nfB:
        if t not in src and (t ^ e) in SA and (t ^ e) not in used: src[t] = t ^ e; used.add(t ^ e)
    xu, yv = inpset[u], inpset[n + v]
    def cat(a, side):
        if a == xu: return 'xu'
        if a == yv: return 'yv'
        if a in inpset: return 'x*' if inpset.index(a) < n else 'y*'
        if side == 'B':
            return 'N' if a not in src else ('K' if src[a] == a else 'P')
        return 'D' if a not in used else 'K'
    sig = []; edits = 0; new = 0; pert = 0
    for t, (op, args) in nfB.items():
        if t not in src:
            new += 1; sig.append('new:%s(%s)' % ('AON'[op], ','.join(sorted(cat(a, 'B') for a in args)))); continue
        if src[t] != t: pert += 1
        opA, argsA = nfA[src[t]]
        mapped = set(src.get(a, a) if a not in inpset else a for a in args)
        newargs = [a for a in args if a not in inpset and a not in src]
        mappedset = set(a if a in inpset else src[a] for a in args if a in inpset or a in src)
        add = [a for a in args if (a in inpset and a not in argsA) or (a not in inpset and (a not in src or src[a] not in argsA))]
        rem = [a for a in argsA if a not in mappedset]
        if op != opA:
            edits += 1; sig.append('op:%s>%s' % ('AON'[opA], 'AON'[op]))
        if add or rem:
            edits += max(len(add), len(rem))
            sig.append('%s:+%s-%s' % ('AON'[op], ''.join(sorted(cat(a, 'B') for a in add)), ''.join(sorted(cat(a, 'A') for a in rem))))
    dele = [t for t in nfA if t not in used]
    for t in dele:
        op, args = nfA[t]; sig.append('del:%s' % 'AON'[op])
    c = new + len(dele) + edits
    return c, sorted(sig), dict(new=new, dele=len(dele), edits=edits, pert=pert)

def analyse_pair(G, A, Ap, kind, n, u, v, topk=40):
    a = G.get(A, kind); b = G.get(Ap, kind)
    if a['k'] is None or b['k'] is None: return None
    e = 1 << (u * n + v); inp = G.inp; inpset = inp
    CA, CB = a['circs'], b['circs']
    SA = [frozenset(c) for c in CA]; SB = [frozenset(c) for c in CB]
    U = set().union(*SA, *SB) | set(t ^ e for s in SA for t in s)
    idx = {t: i for i, t in enumerate(U)}
    MA = setmat(SA, idx); MB = setmat(SB, idx)
    MAx = MA.copy()
    for i, s in enumerate(SA):
        for t in s: MAx[i, idx[t ^ e]] = 1
    O = MA.astype(np.int32) @ MB.T.astype(np.int32)       # shared node functions
    lenA = MA.sum(1).astype(np.int32); lenB = MB.sum(1).astype(np.int32)
    newB = lenB[None, :] - O                                # gates of B not in A
    ext_ab = (O == lenA[:, None])                           # A circuit inside B circuit
    ext_ba = (O == lenB[None, :])
    r = dict(kA=a['k'], kB=b['k'], nA=len(CA), nB=len(CB), stA=a['status'], stB=b['status'],
             dsA=len(set(SA)), dsB=len(set(SB)),
             best_overlap=int(O.max()), edit=int(newB.min()),
             ext_ab=bool(ext_ab.any()), ext_ba=bool(ext_ba.any()))
    r['ext_ab_new'] = int(newB[ext_ab].min()) if r['ext_ab'] else None
    r['ext_ba_new'] = int((lenA[:, None] - O)[ext_ba].min()) if r['ext_ba'] else None
    coreA = frozenset.intersection(*SA) if SA else frozenset(); coreB = frozenset.intersection(*SB) if SB else frozenset()
    r['coreA'] = len(coreA); r['coreB'] = len(coreB); r['core_shared'] = len(coreA & coreB)
    r['core_pert'] = len(set(t ^ e for t in coreA) & coreB)
    # NOT stats
    na = [nots(n, c, inp) for c in CA]; nb = [nots(n, c, inp) for c in CB]
    r['notA'] = (min(len(x) for x in na), max(len(x) for x in na)); r['notB'] = (min(len(x) for x in nb), max(len(x) for x in nb))
    r['notA_internal'] = any(not y for x in na for y in x); r['notB_internal'] = any(not y for x in nb for y in x)
    nfA_ = [frozenset(next(iter(ar)) for t, (op, ar) in c.items() if op == 2) for c in CA]
    nfB_ = [frozenset(next(iter(ar)) for t, (op, ar) in c.items() if op == 2) for c in CB]
    r['notset_same'] = bool(set(nfA_) & set(nfB_))
    # rewrite: shortlist by matched-with-perturbation score
    Ox = MAx.astype(np.int32) @ MB.T.astype(np.int32)
    score = (lenB[None, :] - np.minimum(Ox, lenB[None, :])) + (lenA[:, None] - np.minimum(Ox, lenA[:, None]))
    flat = np.argsort(score, axis=None)[:topk]
    best = None
    for f in flat:
        i, j = divmod(int(f), len(CB))
        c, sig, st = diff(CA[i], CB[j], e, inpset, n, u, v)
        if best is None or c < best[0] or (c == best[0] and len(sig) < len(best[1])): best = (c, sig, st)
    r['rw_cost'], r['rw_sig'], r['rw_stats'] = best[0], best[1], best[2]
    return r

def features(n, A, u, v):
    rows = grid_rows(n, A)
    cols = [sum(((A >> (w * n + vv)) & 1) << w for w in range(n)) for vv in range(n)]
    f = {}
    f['add'] = not (A >> (u * n + v) & 1)
    full = (1 << n) - 1
    f['row'] = 'empty' if rows[u] == 0 else 'full' if rows[u] == full else 'twin' if rows.count(rows[u]) > 1 else 'plain'
    f['col'] = 'empty' if cols[v] == 0 else 'full' if cols[v] == full else 'twin' if cols.count(cols[v]) > 1 else 'plain'
    B = A ^ (1 << (u * n + v))
    rows2 = grid_rows(n, B)
    cols2 = [sum(((B >> (w * n + vv)) & 1) << w for w in range(n)) for vv in range(n)]
    f['row2'] = 'empty' if rows2[u] == 0 else 'full' if rows2[u] == full else 'twin' if rows2.count(rows2[u]) > 1 else 'plain'
    f['col2'] = 'empty' if cols2[v] == 0 else 'full' if cols2[v] == full else 'twin' if cols2.count(cols2[v]) > 1 else 'plain'
    # twin classes (distinct nonzero rows/cols) before and after
    f['dr'] = len(set(rows2)) - len(set(rows)); f['dc'] = len(set(cols2)) - len(set(cols))
    return f

if __name__ == '__main__':
    n = int(sys.argv[1]); R = load(sys.argv[2]); outp = sys.argv[3]
    G = Grids(n, R)
    if '--all' in sys.argv: bases = list(range(1 << (n * n)))
    else: bases = sorted(set(g for g, k in R))
    rows = []
    for A in bases:
        for u in range(n):
            for v in range(n):
                Ap = A ^ (1 << (u * n + v))
                for kind in 'cm':
                    r = analyse_pair(G, A, Ap, kind, n, u, v)
                    if r is None: continue
                    r.update(features(n, A, u, v)); r.update(A=A, Ap=Ap, u=u, v=v, kind=kind)
                    rows.append(r)
    json.dump(rows, open(outp + '.json', 'w'))
    print('pairs', len(rows))
