"""Fence-split exact synthesis for n-input truth tables (n<=6), AND/OR/NOT fan-in 2.
usage: fence.py n table k [--notmax M] [--depth D] [--procs P] [--secs S] [--solver kissat404]
Splits the search by level structure (fence); each fence is an independent SAT instance.
A gate's level = 1 + max level of its operands (inputs level 0)."""
import sys, time, argparse, itertools, os
from multiprocessing import Pool
from pysat.card import CardEnc, EncType
from pysat.solvers import Solver

def fences(k, maxdepth):
    # compositions of k into D>=1 levels, last level size 1, n_L <= 2*sum(later) for L<D
    out = []
    def rec(rem, cur):
        if rem == 0:
            if cur and cur[-1] == 1 and len(cur) <= maxdepth:
                ok = all(cur[L] <= 2 * sum(cur[L+1:]) for L in range(len(cur) - 1))
                if ok: out.append(tuple(cur))
            return
        if len(cur) >= maxdepth: return
        for s in range(1, rem + 1):
            rec(rem - s, cur + [s])
    rec(k, [])
    return out

def encode(n, f, k, fence, notmax):
    P = 1 << n
    nv = [0]
    def new():
        nv[0] += 1; return nv[0]
    cl = []
    lvl = [0] * n
    for L, sz in enumerate(fence, 1): lvl += [L] * sz
    N = n + k
    x = [None] * N  # x[w][t]: value of wire w at t (inputs: constants)
    for w in range(n, N): x[w] = [new() for t in range(P)]
    def val(w, t):  # returns ('c', bool) or ('v', var)
        if w < n: return ('c', bool(t >> w & 1))
        return ('v', x[w][t])
    sels = []; reads = {w: [] for w in range(N)}; notsel = []
    for g in range(k):
        w = n + g; L = lvl[w]
        cand = []
        for a in range(w):
            if lvl[a] >= L: continue
            if lvl[a] == L - 1: cand.append(('N', a, a))
            for b in range(a + 1, w):
                if lvl[b] >= L: continue
                if max(lvl[a], lvl[b]) != L - 1: continue
                cand.append(('A', a, b)); cand.append(('O', a, b))
        S = []
        for (op, a, b) in cand:
            s = new(); S.append((s, op, a, b))
            reads[a].append(s)
            if b != a: reads[b].append(s)
            if op == 'N': notsel.append(s)
            for t in range(P):
                xt = x[w][t]
                if op == 'N':
                    ka, va = val(a, t)
                    if ka == 'c': cl.append([-s, -xt] if va else [-s, xt])
                    else: cl.append([-s, -xt, -va]); cl.append([-s, xt, va])
                    continue
                ka, va = val(a, t); kb, vb = val(b, t)
                # literal lists for a and b being true
                def lit(kind, v, pos):
                    if kind == 'c': return None if (v == pos) else 'F'  # None: satisfied-true; 'F': false
                    return v if pos else -v
                if op == 'A':
                    # x -> a ; x -> b ; a & b -> x
                    for (kd, vv) in ((ka, va), (kb, vb)):
                        if kd == 'c':
                            if not vv: cl.append([-s, -xt])
                        else: cl.append([-s, -xt, vv])
                    c = [-s, xt]; skip = False
                    for (kd, vv) in ((ka, va), (kb, vb)):
                        if kd == 'c':
                            if not vv: skip = True
                        else: c.append(-vv)
                    if not skip: cl.append(c)
                else:
                    for (kd, vv) in ((ka, va), (kb, vb)):
                        if kd == 'c':
                            if vv: cl.append([-s, xt])
                        else: cl.append([-s, xt, -vv])
                    c = [-s, -xt]; skip = False
                    for (kd, vv) in ((ka, va), (kb, vb)):
                        if kd == 'c':
                            if vv: skip = True
                        else: c.append(vv)
                    if not skip: cl.append(c)
        if not S: return None
        sl = [s for s, *_ in S]
        enc = CardEnc.equals(lits=sl, bound=1, top_id=nv[0], encoding=EncType.seqcounter)
        cl += enc.clauses; nv[0] = max(nv[0], enc.nv)
        sels.append(S)
    # output
    for t in range(P): cl.append([x[N - 1][t]] if f >> t & 1 else [-x[N - 1][t]])
    # all gates used
    for w in range(n, N - 1):
        if not reads[w]: return None
        cl.append(list(reads[w]))
    # symmetry: consecutive gates in same level ordered strictly by candidate index
    for g in range(k - 1):
        w = n + g
        if lvl[w] != lvl[w + 1]: continue
        A = [s for s, *_ in sels[g]]; B = [s for s, *_ in sels[g + 1]]
        assert len(A) == len(B)
        pre = []  # pre[m] = OR of A[0..m-1]
        acc = None
        for m in range(len(A)):
            if m == 0: cl.append([-B[0]])
            else: cl.append([-B[m]] + A[:m])
    # no gate equals an input or another gate's function, and none constant
    for w in range(n, N):
        cl.append([x[w][t] for t in range(P)]); cl.append([-x[w][t] for t in range(P)])
        for a in range(n):
            cl.append([(-x[w][t] if t >> a & 1 else x[w][t]) for t in range(P)])
    if os.environ.get('DISTINCT','1')=='1':
        for i in range(n, N):
            for j in range(i + 1, N):
                ds = []
                for t in range(P):
                    d = new(); ds.append(d)
                    a, b = x[i][t], x[j][t]
                    cl.append([-d, a, b]); cl.append([-d, -a, -b])
                cl.append(ds)
    if os.environ.get('NONOT2','1')=='1':
        isn = {}
        for g, S in enumerate(sels):
            isn[n + g] = [s for s, op, a, b in S if op == 'N']
        for g, S in enumerate(sels):
            for s, op, a, b in S:
                if op == 'N' and a >= n:
                    for s2 in isn[a]: cl.append([-s, -s2])
    if notmax is not None and notsel:
        enc = CardEnc.atmost(lits=notsel, bound=notmax, top_id=nv[0], encoding=EncType.seqcounter)
        cl += enc.clauses; nv[0] = max(nv[0], enc.nv)
    return cl, sels, x

def decode(n, k, sels, model):
    ms = set(l for l in model if l > 0); g = []
    for S in sels:
        for s, op, a, b in S:
            if s in ms: g.append((op, a, b)); break
    return g

def check(n, f, g):
    for t in range(1 << n):
        v = [bool(t >> i & 1) for i in range(n)]
        for op, a, b in g:
            v.append((not v[a]) if op == 'N' else (v[a] and v[b]) if op == 'A' else (v[a] or v[b]))
        if v[-1] != bool(f >> t & 1): return False
    return True

def work(args):
    n, f, k, fence, notmax, solver, secs = args
    t0 = time.time()
    e = encode(n, f, k, fence, notmax)
    if e is None: return (fence, 'EMPTY', None, 0.0)
    cl, sels, x = e
    with Solver(name=solver, bootstrap_with=cl) as S:
        if secs:
            import threading
            tm = threading.Timer(secs, lambda: S.interrupt()); tm.start()
            r = S.solve_limited(expect_interrupt=True); tm.cancel()
        else:
            r = S.solve()
        g = decode(n, k, sels, S.get_model()) if r else None
    return (fence, 'SAT' if r else ('UNSAT' if r is False else 'TIMEOUT'), g, time.time() - t0)

if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('n', type=int); ap.add_argument('f', type=int); ap.add_argument('k', type=int)
    ap.add_argument('--notmax', type=int); ap.add_argument('--depth', type=int, default=99)
    ap.add_argument('--procs', type=int, default=os.cpu_count()); ap.add_argument('--secs', type=float, default=0)
    ap.add_argument('--solver', default='cadical195'); ap.add_argument('--all', action='store_true')
    a = ap.parse_args()
    F = fences(a.k, a.depth)
    # cheap heuristic order: fewer levels first? keep natural, small fences first
    F.sort(key=lambda fc: (len(fc), fc))
    t0 = time.time(); found = None; stat = {}; tmax = 0
    with Pool(a.procs) as pool:
        for fence, res, g, dt in pool.imap_unordered(work, [(a.n, a.f, a.k, fc, a.notmax, a.solver, a.secs) for fc in F]):
            stat[res] = stat.get(res, 0) + 1; tmax = max(tmax, dt)
            if res == 'SAT':
                assert check(a.n, a.f, g), 'BAD'
                found = (fence, g)
                if not a.all:
                    pool.terminate(); break
    el = time.time() - t0
    if found:
        print('SAT', a.n, a.f, a.k, 'fence=%s' % (found[0],), 'wall=%.1f' % el, 'nots=%d' % sum(1 for x in found[1] if x[0] == 'N'), found[1], flush=True)
    else:
        print('UNSAT' if 'TIMEOUT' not in stat else 'INCOMPLETE', a.n, a.f, a.k, 'fences=%d' % len(F), stat, 'wall=%.1f maxfence=%.1f' % (el, tmax), flush=True)
