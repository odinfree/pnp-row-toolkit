import argparse
import json
import sys
import time

ap = argparse.ArgumentParser()
ap.add_argument('satx')
ap.add_argument('table', type=int)
ap.add_argument('k', type=int)
ap.add_argument('--n', type=int, default=6)
ap.add_argument('--depth', type=int, default=0)
ap.add_argument('--maxnot', type=int, default=-1)
ap.add_argument('--mono', action='store_true')
ap.add_argument('--lim', type=float, default=600)
ap.add_argument('--solver', default='cd195')
ap.add_argument('--plain', action='store_true')
a = ap.parse_args()
sys.path.insert(0, a.satx)
import satx
from satx import CNF, T, F, neg, distinct_all


class Table:
    def __init__(self, n, t):
        self.N = n
        self.P = 1 << n
        self.tgt = [(t >> p) & 1 for p in range(self.P)]
        self.inp = [[(p >> j) & 1 for p in range(self.P)] for j in range(n)]


def build(g, k, allow_not, depth, maxnot, plain=False):
    c = CNF()
    N, P = g.N, g.P
    v = [[c.new() for p in range(P)] for i in range(k)]
    dep = [[c.new() for l in range(depth + 2)] for i in range(k)] if depth else None

    def val(j, p):
        if j < N:
            return T if g.inp[j][p] else F
        return v[j - N][p]

    sels = []
    ops = []
    nots = []
    readers = [[] for _ in range(N + k)]
    for i in range(k):
        n = N + i
        o = c.new()
        ops.append(o)
        lst = []
        for b in range(n):
            for x in range(b):
                s = c.new()
                lst.append(((b, x, 0), s, (x, b)))
                readers[x].append(s)
                readers[b].append(s)
        if allow_not:
            for x in range(n):
                s = c.new()
                lst.append(((x, -1, 1), s, (x,)))
                readers[x].append(s)
                nots.append(s)
        lst.sort(key=lambda z: z[0])
        sels.append(lst)
        svars = [z[1] for z in lst]
        c.add(svars)
        c.atmost(svars, 1)
        for key, s, opd in lst:
            for p in range(P):
                x = v[i][p]
                if len(opd) == 2:
                    A, B = val(opd[0], p), val(opd[1], p)
                    c.add([-s, o, -x, A])
                    c.add([-s, o, -x, B])
                    c.add([-s, o, x, neg(A), neg(B)])
                    c.add([-s, -o, x, neg(A)])
                    c.add([-s, -o, x, neg(B)])
                    c.add([-s, -o, -x, A, B])
                else:
                    A = val(opd[0], p)
                    c.add([-s, -x, neg(A)])
                    c.add([-s, x, A])
            if len(opd) == 1:
                c.add([-s, -o])
            if depth:
                for w in opd:
                    if w >= N:
                        for l in range(1, depth + 1):
                            c.add([-s, -dep[w - N][l], dep[i][l + 1]])
        if depth:
            c.add([dep[i][1]])
    if depth:
        c.add([-dep[k - 1][depth + 1]])
    if maxnot >= 0 and allow_not:
        c.atmost(nots, maxnot)
    for p in range(P):
        c.add([v[k - 1][p] if g.tgt[p] else -v[k - 1][p]])
    if not plain:
        for i in range(k - 1):
            c.add(readers[N + i])
        for i in range(k - 1):
            for key2, s2, opd2 in sels[i + 1]:
                if N + i in opd2:
                    continue
                c.add([-s2] + [s for key, s, _ in sels[i] if key <= key2])
        distinct_all(c, g, v)

    def decode(model):
        ms = set(l for l in model if l > 0)
        gates = []
        for i in range(k):
            opd = [opd for key, s, opd in sels[i] if s in ms][0]
            if len(opd) == 1:
                gates.append(('N', opd[0], opd[0]))
            else:
                gates.append(('O' if ops[i] in ms else 'A', opd[0], opd[1]))
        return gates

    return c, decode


def verify(n, t, gates, depth, maxnot, mono):
    d = [0] * n
    for op, x, y in gates:
        d.append(1 + max(d[x], d[y]))
    for p in range(1 << n):
        val = [(p >> j) & 1 for j in range(n)]
        for op, x, y in gates:
            val.append(val[x] & val[y] if op == 'A' else val[x] | val[y] if op == 'O' else 1 - val[x])
        if val[-1] != (t >> p) & 1:
            return False, d[-1]
    nn = sum(op == 'N' for op, _, _ in gates)
    if depth and d[-1] > depth:
        return False, d[-1]
    if maxnot >= 0 and nn > maxnot:
        return False, d[-1]
    if mono and nn:
        return False, d[-1]
    return True, d[-1]


g = Table(a.n, a.table)
t0 = time.time()
c, decode = build(g, a.k, not a.mono, a.depth, a.maxnot, a.plain)
res, model = satx.run_solver(a.solver, c.cl, a.lim)
out = dict(plain=a.plain, table=a.table, k=a.k, depth=a.depth, maxnot=a.maxnot, mono=a.mono, solver=a.solver,
           res={True: 'SAT', False: 'UNSAT', None: 'TIMEOUT'}[res], secs=round(time.time() - t0, 2))
if res:
    gates = decode(model)
    ok, dd = verify(a.n, a.table, gates, a.depth, a.maxnot, a.mono)
    out.update(circ=satx.fmt(gates), check='OK' if ok else 'FAIL', gates=len(gates), outdepth=dd,
               nots=sum(op == 'N' for op, _, _ in gates))
print(json.dumps(out), flush=True)
