import sys
import time
import json
import multiprocessing as mp
import argparse
from pysat.solvers import Solver
from pysat.card import CardEnc, EncType

T, F = 'T', 'F'


def neg(l):
    if l == T:
        return F
    if l == F:
        return T
    return -l


class Grid:
    def __init__(self, r, q, hexs):
        self.r, self.q = r, q
        t = int(hexs, 16)
        self.hex = hexs
        self.P = r * q
        self.tgt = [(t >> p) & 1 for p in range(self.P)]
        self.N = r + q
        self.inp = [[1 if p // q == j else 0 for p in range(self.P)] for j in range(r)]
        self.inp += [[1 if p % q == j else 0 for p in range(self.P)] for j in range(q)]

    def trivial(self):
        return not any(self.tgt) or any(self.inp[j] == self.tgt for j in range(self.N))

    def lower(self, allow_not):
        r, q = self.r, self.q
        rows = [tuple(self.tgt[u * q:(u + 1) * q]) for u in range(r)]
        cols = [tuple(self.tgt[u * q + v] for u in range(r)) for v in range(q)]
        if allow_not:
            gx = max(rows.count(x) for x in rows)
            gy = max(cols.count(x) for x in cols)
            need = (r - gx) + (q - gy)
        else:
            def sub(a, b):
                return all(x <= y for x, y in zip(a, b))
            ax = sum(1 for a in rows if all(sub(a, b) for b in rows))
            ay = sum(1 for a in cols if all(sub(a, b) for b in cols))
            need = (r - ax) + (q - ay)
        return max(1, need - 1)


class CNF:
    def __init__(self):
        self.top = 0
        self.cl = []

    def new(self):
        self.top += 1
        return self.top

    def add(self, lits):
        out = []
        for l in lits:
            if l == T:
                return
            if l == F:
                continue
            out.append(l)
        self.cl.append(out)

    def atmost(self, lits, k, enc=EncType.seqcounter):
        if k >= len(lits):
            return
        res = CardEnc.atmost(lits, k, top_id=self.top, encoding=enc)
        self.top = max(self.top, res.nv)
        self.cl.extend(res.clauses)


def distinct_all(c, g, v, act=None):
    k = len(v)
    P = g.P
    for i in range(k):
        pre = [] if act is None else [-act[i]]
        if i < k - 1:
            c.add(pre + list(v[i]))
            c.add(pre + [-x for x in v[i]])
        for j in range(g.N):
            c.add(pre + [v[i][p] if g.inp[j][p] == 0 else -v[i][p] for p in range(P)])
        if i < k - 1:
            c.add(pre + [-v[i][p] if g.tgt[p] else v[i][p] for p in range(P)])
        for j in range(i + 1, k):
            ds = []
            for p in range(P):
                d = c.new()
                c.add([-d, v[i][p], v[j][p]])
                c.add([-d, -v[i][p], -v[j][p]])
                ds.append(d)
            c.add(pre + ds)


def enc_a(g, k, allow_not):
    c = CNF()
    N, P = g.N, g.P
    v = [[c.new() for p in range(P)] for i in range(k)]

    def val(j, p):
        if j < N:
            return T if g.inp[j][p] else F
        return v[j - N][p]

    sels = []
    ops = []
    readers = [[] for _ in range(N + k)]
    for i in range(k):
        n = N + i
        o = c.new()
        ops.append(o)
        lst = []
        for b in range(n):
            for a in range(b):
                s = c.new()
                lst.append(((b, a, 0), s, (a, b)))
                readers[a].append(s)
                readers[b].append(s)
        if allow_not:
            for a in range(n):
                s = c.new()
                lst.append(((a, -1, 1), s, (a,)))
                readers[a].append(s)
        lst.sort(key=lambda x: x[0])
        sels.append(lst)
        svars = [x[1] for x in lst]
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
    for p in range(P):
        c.add([v[k - 1][p] if g.tgt[p] else -v[k - 1][p]])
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
            sel = [opd for key, s, opd in sels[i] if s in ms]
            opd = sel[0]
            if len(opd) == 1:
                gates.append(('N', opd[0], opd[0]))
            else:
                gates.append(('O' if ops[i] in ms else 'A', opd[0], opd[1]))
        return gates

    return c, decode


def enc_b(g, k, allow_not, irred=True, n1=True, order=True, card='seq', needread=False):
    c = CNF()
    N, P = g.N, g.P
    G = k
    v = [[c.new() for p in range(P)] for i in range(G)]
    act = [c.new() for i in range(G)]
    isor = [c.new() for i in range(G)]
    isnot = [c.new() for i in range(G)] if allow_not else [None] * G
    andv = [c.new() for i in range(G)]
    orv = [c.new() for i in range(G)]
    m = [[c.new() for a in range(N + i)] for i in range(G)]

    def val(j, p):
        if j < N:
            return T if g.inp[j][p] else F
        return v[j - N][p]

    c.add([act[G - 1]])
    for i in range(G - 1):
        c.add([-act[i], act[i + 1]])
    for i in range(G):
        n = N + i
        c.add([act[i], -isor[i]])
        for a in range(n):
            c.add([act[i], -m[i][a]])
        c.add([-andv[i], act[i]])
        c.add([-andv[i], -isor[i]])
        c.add([-orv[i], act[i]])
        c.add([-orv[i], isor[i]])
        c.add([-act[i], -isor[i], orv[i]])
        if allow_not:
            nt = isnot[i]
            c.add([act[i], -nt])
            c.add([-nt, -isor[i]])
            c.add([-andv[i], -nt])
            c.add([-act[i], isor[i], nt, andv[i]])
            c.add([-nt] + m[i])
            for b in range(n):
                for a in range(b):
                    c.add([-nt, -m[i][a], -m[i][b]])
        else:
            c.add([-act[i], isor[i], andv[i]])
        mono = [-act[i]] + ([isnot[i]] if allow_not else [])
        c.add(mono + m[i])
        for a in range(n):
            c.add(mono + [-m[i][a]] + [m[i][b] for b in range(n) if b != a])
        for h in range(i + 1, G):
            c.add([act[i], -m[h][N + i]])
        for p in range(P):
            x = v[i][p]
            zs = []
            ws = []
            for a in range(n):
                A = val(a, p)
                c.add([-andv[i], -m[i][a], -x, A])
                c.add([-orv[i], -m[i][a], x, neg(A)])
                if allow_not:
                    c.add([-isnot[i], -m[i][a], -x, neg(A)])
                    c.add([-isnot[i], -m[i][a], x, A])
                if A == F:
                    zs.append(m[i][a])
                elif A == T:
                    ws.append(m[i][a])
                else:
                    z = c.new()
                    c.add([-z, m[i][a]])
                    c.add([-z, -A])
                    zs.append(z)
                    w = c.new()
                    c.add([-w, m[i][a]])
                    c.add([-w, A])
                    ws.append(w)
            c.add([-andv[i], x] + zs)
            c.add([-orv[i], -x] + ws)
    for p in range(P):
        c.add([v[G - 1][p] if g.tgt[p] else -v[G - 1][p]])
    for i in range(G - 1):
        c.add([-act[i]] + [m[h][N + i] for h in range(i + 1, G)])
    cost = [x for row in m for x in row] + [-a for a in act]
    if allow_not:
        cost += isnot
    c.atmost(cost, k + G, {'seq': EncType.seqcounter, 'tot': EncType.totalizer, 'kmt': EncType.kmtotalizer, 'sn': EncType.sortnetwrk}[card])
    if needread:
        rd = []
        for j in range(N):
            x = c.new()
            c.add([-x] + [m[i][j] for i in range(G)])
            rd.append(x)
        rows = [tuple(g.tgt[u * g.q:(u + 1) * g.q]) for u in range(g.r)]
        cols = [tuple(g.tgt[u * g.q + vv] for u in range(g.r)) for vv in range(g.q)]
        if allow_not:
            gx = max(rows.count(x) for x in rows)
            gy = max(cols.count(x) for x in cols)
            c.atmost([-x for x in rd[:g.r]], gx)
            c.atmost([-x for x in rd[g.r:]], gy)
        else:
            def sub(a, b):
                return all(x <= y for x, y in zip(a, b))
            for u in range(g.r):
                if not all(sub(rows[u], b) for b in rows):
                    c.add([rd[u]])
            for vv in range(g.q):
                if not all(sub(cols[vv], b) for b in cols):
                    c.add([rd[g.r + vv]])
    distinct_all(c, g, v, act)
    if n1:
        for i in range(G - 1):
            for h in range(i + 1, G):
                others = [m[h2][N + i] for h2 in range(i + 1, G) if h2 != h]
                c.add([-andv[i], -andv[h], -m[h][N + i]] + others)
                c.add([-orv[i], -orv[h], -m[h][N + i]] + others)
    if order:
        for i in range(G - 1):
            j = i + 1
            eq = []
            for p in range(P):
                e = c.new()
                c.add([-e, -v[i][p], v[j][p]])
                c.add([-e, v[i][p], -v[j][p]])
                eq.append(e)
            ys = []
            for p in range(P):
                y = c.new()
                c.add([-y, -v[i][p]])
                c.add([-y, v[j][p]])
                for p2 in range(p):
                    c.add([-y, eq[p2]])
                ys.append(y)
            c.add([-act[i], m[j][N + i]] + ys)
    if irred:
        for i in range(G):
            n = N + i
            for a in range(n):
                ra = []
                ro = []
                for p in range(P):
                    A = val(a, p)
                    if A != T:
                        y = c.new()
                        c.add([-y, neg(A)])
                        for b in range(n):
                            if b != a:
                                c.add([-y, -m[i][b], val(b, p)])
                        ra.append(y)
                    if A != F:
                        y = c.new()
                        c.add([-y, A])
                        for b in range(n):
                            if b != a:
                                c.add([-y, -m[i][b], neg(val(b, p))])
                        ro.append(y)
                c.add([-andv[i], -m[i][a]] + ra)
                c.add([-orv[i], -m[i][a]] + ro)

    def decode(model):
        ms = set(l for l in model if l > 0)
        gates = []
        nodemap = list(range(N))
        for i in range(G):
            if act[i] not in ms:
                nodemap.append(None)
                continue
            mem = [nodemap[a] for a in range(N + i) if m[i][a] in ms]
            if allow_not and isnot[i] in ms:
                gates.append(('N', mem[0], mem[0]))
            else:
                op = 'O' if isor[i] in ms else 'A'
                cur = mem[0]
                for b in mem[1:]:
                    gates.append((op, cur, b))
                    cur = N + len(gates) - 1
            nodemap.append(N + len(gates) - 1)
        return gates

    return c, decode


def check(g, gates, allow_not):
    N = g.N
    for p in range(g.P):
        val = [g.inp[j][p] for j in range(N)]
        for op, a, b in gates:
            assert a < len(val) and b < len(val)
            if op == 'A':
                val.append(val[a] & val[b])
            elif op == 'O':
                val.append(val[a] | val[b])
            else:
                assert allow_not
                val.append(1 - val[a])
        if val[-1] != g.tgt[p]:
            return False
    return True


def fmt(gates):
    return ' '.join('N%d' % a if op == 'N' else '%s%d,%d' % (op, a, b) for op, a, b in gates)


ENC = {'a': enc_a, 'b': enc_b}


OPTS = {}


def solve_once(solver, clauses):
    s = Solver(name=solver, bootstrap_with=clauses)
    res = s.solve()
    model = s.get_model() if res else None
    s.delete()
    return res, model


def child(conn, solver, clauses):
    conn.send(solve_once(solver, clauses))
    conn.close()


def run_solver(solver, clauses, limit):
    if not limit:
        return solve_once(solver, clauses)
    ctx = mp.get_context('fork')
    a, b = ctx.Pipe(duplex=False)
    p = ctx.Process(target=child, args=(b, solver, clauses))
    p.start()
    b.close()
    if a.poll(limit):
        res, model = a.recv()
        p.join()
        return res, model
    p.kill()
    p.join()
    return None, None


def level(g, kind, k, enc, solver='cd195', limit=None):
    allow_not = kind == 'c'
    t0 = time.time()
    c, decode = ENC[enc](g, k, allow_not, **(OPTS if enc == 'b' else {}))
    tb = time.time() - t0
    t1 = time.time()
    res, model = run_solver(solver, c.cl, limit)
    ts = time.time() - t1
    gates = None
    if res:
        gates = decode(model)
        assert check(g, gates, allow_not), 'decoded circuit fails'
        assert len(gates) <= k
    return dict(k=k, res={True: 'SAT', False: 'UNSAT', None: 'TIMEOUT'}[res], build=round(tb, 3), solve=round(ts, 3),
                nv=c.top, nc=len(c.cl), circ=fmt(gates) if gates else None)


def minsize(g, kind, enc, kstart=None, kmax=40, limit=None, solver='cd195'):
    if g.trivial():
        return dict(grid=g.hex, kind=kind, enc=enc, k=0, status='exact', levels=[], secs=0.0)
    k = kstart if kstart is not None else g.lower(kind == 'c')
    levels = []
    t0 = time.time()
    while k <= kmax:
        rem = None if limit is None else limit - (time.time() - t0)
        if rem is not None and rem <= 0:
            return dict(grid=g.hex, kind=kind, enc=enc, k='>=%d' % k, status='timeout', levels=levels, secs=round(time.time() - t0, 3))
        lv = level(g, kind, k, enc, solver, rem)
        levels.append(lv)
        if lv['res'] == 'SAT':
            return dict(grid=g.hex, kind=kind, enc=enc, k=k, status='exact', levels=levels, secs=round(time.time() - t0, 3), circ=lv['circ'])
        if lv['res'] == 'TIMEOUT':
            return dict(grid=g.hex, kind=kind, enc=enc, k='>=%d' % k, status='timeout', levels=levels, secs=round(time.time() - t0, 3))
        k += 1
    return dict(grid=g.hex, kind=kind, enc=enc, k='>%d' % kmax, status='kmax', levels=levels, secs=round(time.time() - t0, 3))


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest='cmd', required=True)
    a = sub.add_parser('min')
    a.add_argument('r', type=int)
    a.add_argument('q', type=int)
    a.add_argument('hex')
    a.add_argument('kind', choices=['c', 'm'])
    a.add_argument('--enc', default='b', choices=list(ENC))
    a.add_argument('--kstart', type=int)
    a.add_argument('--lim', type=float)
    a.add_argument('--solver', default='cd195')
    a.add_argument('--kmax', type=int, default=40)
    b = sub.add_parser('level')
    b.add_argument('r', type=int)
    b.add_argument('q', type=int)
    b.add_argument('hex')
    b.add_argument('kind', choices=['c', 'm'])
    b.add_argument('k', type=int)
    b.add_argument('--enc', default='b', choices=list(ENC))
    b.add_argument('--lim', type=float)
    b.add_argument('--solver', default='cd195')
    for p in (a, b):
        p.add_argument('--opts', default='')
    x = ap.parse_args()
    for kv in filter(None, x.opts.split(',')):
        key, val = kv.split('=')
        OPTS[key] = val if key == 'card' else val == '1'
    g = Grid(x.r, x.q, x.hex)
    if x.cmd == 'min':
        print(json.dumps(minsize(g, x.kind, x.enc, x.kstart, kmax=x.kmax, limit=x.lim, solver=x.solver)))
    else:
        print(json.dumps(level(g, x.kind, x.k, x.enc, x.solver, x.lim)))


if __name__ == '__main__':
    main()

