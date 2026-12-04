"""SAT-based exact synthesis for promise grids (one x_u and one y_v true; cell (u,v) = bit u*q+v).

Gates: fan-in-2 AND / OR, and NOT (counted) in mode c; AND / OR only in mode m.
Level k query: "is there a circuit with exactly k gates in normal form?"  Called for k = kstart, kstart+1, ...;
like the DFS solver, level k assumes all smaller levels were refuted (minimality), which justifies the
normal-form constraints below.

Encodings (ENC):
  ssv  one selection variable per (gate, operand pair) and per (gate, NOT operand); values via 6-clause
       gate-function clauses (Kojevnikov-Kulikov-Yaroslavtsev / Knuth / Haaswijk SSV).
  msv  one-hot first and second operand (a < b), operand-value variables A,B per row, gate type vars
       (Haaswijk MSV-style, linear in nodes).
Symmetry breaking / redundant constraints (SB bits, default all):
  1  all gates used (every non-output gate is read)
  2  distinct tables; no gate equals an input, a constant, or the target (except the output)
  4  canonical order: for j < p, if gate p reads no gate in [j, p-1], then T_j < T_p (unsigned value of the
     truth table word, as the DFS normal form N4).  Exactly one order per circuit DAG with distinct tables.
  8  grid automorphisms: T_first <= sigma(T_g) for every gate g that reads only inputs (lex-leader on the
     first gate of the orbit)
 16  no-reapply / absorption clauses  (redundant given 2, helps propagation)
Constants are never useful: AND(x_u,x_u') = 0 is forbidden by SB 2.
"""
import sys, os, time, itertools
from pysat.solvers import Solver
from pysat.card import CardEnc, EncType


def threshold_grid(t):
    n = len(t); a = 0
    for u in range(n):
        for v in range(n):
            if sum(1 for i in range(u + 1) if t[i] <= v) % 2:
                a |= 1 << (u * n + v)
    return a


def automorphisms(r, q, f):
    """cell permutations (as lists mu[cell]) from row/col permutations (and transposition if r==q) fixing f,
    identity excluded"""
    out = []
    P = r * q
    for pr in itertools.permutations(range(r)):
        for pc in itertools.permutations(range(q)):
            for tr in ([False, True] if r == q else [False]):
                mu = [0] * P
                for u in range(r):
                    for v in range(q):
                        if not tr:
                            mu[u * q + v] = pr[u] * q + pc[v]
                        else:
                            mu[u * q + v] = pc[v] * q + pr[u]
                g = 0
                for c in range(P):
                    if f >> c & 1:
                        g |= 1 << mu[c]
                if g == f and any(mu[c] != c for c in range(P)):
                    out.append(mu)
    return out


class Enc:
    def __init__(self, r, q, f, k, allow_not, enc='ssv', sb=63, autos=None):
        self.r, self.q, self.f, self.k, self.allow_not = r, q, f, k, allow_not
        P = r * q; self.P = P
        self.nin = r + q
        # input tables
        self.intab = [sum(1 << (u * q + v) for v in range(q)) for u in range(r)] + \
                     [sum(1 << (u * q + v) for u in range(r)) for v in range(q)]
        self.nv = 0
        self.cl = []
        self.x = [[self.new() for t in range(P)] for i in range(k)]
        self.enc = enc
        if enc == 'ssv':
            self.build_ssv()
        else:
            self.build_msv()
        self.common(sb, autos or [])

    def new(self):
        self.nv += 1
        return self.nv

    # value of node j at row t: True/False constant for inputs, else literal
    def val(self, j, t):
        if j < self.nin:
            return bool(self.intab[j] >> t & 1)
        return self.x[j - self.nin][t]

    def add(self, c):
        # simplify constants: c contains ints (literals) or bools
        out = []
        for l in c:
            if l is True:
                return
            if l is False:
                continue
            out.append(l)
        self.cl.append(out)

    def exactly_one(self, lits):
        if not lits:
            self.cl.append([]); return
        self.cl.append(list(lits))
        if len(lits) <= 6:
            for a, b in itertools.combinations(lits, 2):
                self.cl.append([-a, -b])
        else:
            e = CardEnc.atmost(lits=list(lits), bound=1, top_id=self.nv, encoding=EncType.seqcounter)
            self.nv = max(self.nv, e.nv)
            self.cl.extend(e.clauses)

    @staticmethod
    def neg(l):
        return (not l) if isinstance(l, bool) else -l

    def build_ssv(self):
        k, P, nin = self.k, self.P, self.nin
        self.sel = []      # per gate: dict (j,kk) -> var ; NOT: (j,None)
        self.op = []       # OR var per gate (binary)
        self.reads = []    # per gate: dict node -> list of selection vars that read it
        for i in range(k):
            N = nin + i
            s = {}
            for j in range(N):
                for kk in range(j + 1, N):
                    s[(j, kk)] = self.new()
                if self.allow_not:
                    s[(j, None)] = self.new()
            self.sel.append(s)
            o = self.new(); self.op.append(o)
            self.exactly_one(list(s.values()))
            rd = {}
            for (j, kk), v in s.items():
                rd.setdefault(j, []).append(v)
                if kk is not None:
                    rd.setdefault(kk, []).append(v)
            self.reads.append(rd)
            for (j, kk), sv in s.items():
                for t in range(P):
                    xi = self.x[i][t]
                    vj = self.val(j, t)
                    if kk is None:
                        self.add([-sv, -xi, self.neg(vj)])
                        self.add([-sv, xi, vj])
                        continue
                    vk = self.val(kk, t)
                    n = self.neg
                    # both 0 -> 0 ; both 1 -> 1 ; mixed -> op
                    self.add([-sv, vj, vk, -xi])
                    self.add([-sv, n(vj), n(vk), xi])
                    self.add([-sv, n(vj), vk, -xi, o]); self.add([-sv, n(vj), vk, xi, -o])
                    self.add([-sv, vj, n(vk), -xi, o]); self.add([-sv, vj, n(vk), xi, -o])

    def build_msv(self):
        k, P, nin = self.k, self.P, self.nin
        self.av, self.bv, self.op, self.nt, self.reads = [], [], [], [], []
        for i in range(k):
            N = nin + i
            a = [self.new() for j in range(N)]
            b = [self.new() for j in range(N)]
            A = [self.new() for t in range(P)]
            B = [self.new() for t in range(P)]
            o = self.new(); nt = self.new() if self.allow_not else None
            self.av.append(a); self.bv.append(b); self.op.append(o); self.nt.append(nt)
            self.exactly_one(a)
            # b: exactly one unless NOT
            if nt:
                self.cl.append([nt] + b)
                for j in range(N):
                    self.cl.append([-nt, -b[j]])
                self.cl.append([-nt, -o])   # canonical op value for NOT
            else:
                self.cl.append(list(b))
            e = CardEnc.atmost(lits=b, bound=1, top_id=self.nv, encoding=EncType.seqcounter)
            self.nv = max(self.nv, e.nv); self.cl.extend(e.clauses)
            # a < b: b_j -> some a_j' with j' < j
            for j in range(N):
                self.cl.append([-b[j]] + [a[jj] for jj in range(j)])
            self.reads.append({j: [a[j], b[j]] for j in range(N)})
            for t in range(P):
                for j in range(N):
                    vj = self.val(j, t)
                    self.add([-a[j], -A[t], vj]); self.add([-a[j], A[t], self.neg(vj)])
                    self.add([-b[j], -B[t], vj]); self.add([-b[j], B[t], self.neg(vj)])
                xi = self.x[i][t]
                g = [nt] if nt else []
                # AND (o=0, nt=0): x <-> A & B
                self.cl.append(g + [o, -xi, A[t]]); self.cl.append(g + [o, -xi, B[t]])
                self.cl.append(g + [o, xi, -A[t], -B[t]])
                # OR
                self.cl.append(g + [-o, xi, -A[t]]); self.cl.append(g + [-o, xi, -B[t]])
                self.cl.append(g + [-o, -xi, A[t], B[t]])
                if nt:
                    self.cl.append([-nt, -xi, -A[t]]); self.cl.append([-nt, xi, A[t]])

    def table_lits(self, i):
        return self.x[i]

    def lex_less(self, act, A, B, strict=True):
        """act -> A < B (or <=) as unsigned integers, A,B lists of literals/bools indexed by bit;
        most significant bit first."""
        P = self.P
        e = act
        n = self.neg
        for t in range(P - 1, -1, -1):
            a, b = A[t], B[t]
            # e -> a <= b
            self.add([-e, n(a), b])
            if t == 0:
                if strict:
                    self.add([-e, n(a)]); self.add([-e, b])  # need a < b at the last bit: a=0,b=1
                break
            e2 = self.new()
            self.add([-e, n(a), n(b), e2])
            self.add([-e, a, b, e2])
            e = e2

    def common(self, sb, autos):
        k, P, nin, f = self.k, self.P, self.nin, self.f
        n = self.neg
        # output
        for t in range(P):
            self.cl.append([self.x[k - 1][t] if f >> t & 1 else -self.x[k - 1][t]])
        if sb & 1:
            for i in range(k - 1):
                c = []
                for p in range(i + 1, k):
                    c += self.reads[p].get(nin + i, [])
                self.cl.append(c)
        if sb & 2:
            for i in range(k):
                X = self.x[i]
                self.cl.append(list(X)); self.cl.append([-l for l in X])
                for tb in self.intab:
                    self.cl.append([(-X[t] if tb >> t & 1 else X[t]) for t in range(P)])
                if i < k - 1:
                    self.cl.append([(-X[t] if f >> t & 1 else X[t]) for t in range(P)])
                for i2 in range(i + 1, k - 1):
                    Y = self.x[i2]
                    ds = []
                    for t in range(P):
                        d = self.new(); ds.append(d)
                        self.cl.append([-d, X[t], Y[t]]); self.cl.append([-d, -X[t], -Y[t]])
                    self.cl.append(ds)
        if sb & 4:
            for p in range(1, k):
                # L[j] true iff p may read a gate in [j, p-1]; L[j] -> OR reads
                for j in range(p):
                    rd = []
                    for g in range(j, p):
                        rd += self.reads[p].get(nin + g, [])
                    L = self.new()
                    self.cl.append([-L] + rd)
                    act = self.new()   # act = not L
                    self.cl.append([L, act])
                    self.lex_less(act, self.x[j], self.x[p], strict=True)
        if (sb & 8) and autos:
            # first gate reads only inputs; for each gate g reading only inputs: T_0 <= sigma(T_g)
            for g in range(k):
                # io_g -> nothing read from gates; we need: if g reads only inputs then constraint.
                # act_g true when g reads no gate
                rdg = []
                for gg in range(g):
                    rdg += self.reads[g].get(nin + gg, [])
                act0 = self.new()
                self.cl.append([act0] + rdg)  # reads no gate -> act0
                for mu in autos:
                    S = [None] * P
                    for c in range(P):
                        S[mu[c]] = self.x[g][c]
                    a2 = self.new(); self.cl.append([-act0, a2])
                    self.lex_less(a2, self.x[0], S, strict=False)
        if sb & 32:
            self.cuts()
        if sb & 16 and self.enc == 'ssv':
            # absorption: gate p = op(j, i) where gate i = op'(j, l): AND(j, AND(j,l)) = AND(j,l) etc.
            # covered by distinct tables; add the binary form: sel_p(j,i) & sel_i(j,l) -> false for
            # same op (dup of i) and different op (= j).  So: never sel_p(j,i) with i reading j.
            for p in range(k):
                for (j, kk), sv in self.sel[p].items():
                    if kk is None:
                        # NOT of a NOT
                        if j >= nin:
                            for (j2, k2), s2 in self.sel[j - nin].items():
                                if k2 is None:
                                    self.cl.append([-sv, -s2])
                        continue
                    for a, b in ((j, kk), (kk, j)):
                        if b >= nin:
                            for (j2, k2), s2 in self.sel[b - nin].items():
                                if k2 is not None and a in (j2, k2):
                                    self.cl.append([-sv, -s2])

    def isnot(self, g):
        if not self.allow_not:
            return None
        if self.enc == 'msv':
            return self.nt[g]
        if not hasattr(self, '_isn'):
            self._isn = {}
        if g not in self._isn:
            v = self.new()
            ls = [sv for (j, kk), sv in self.sel[g].items() if kk is None]
            for l in ls:
                self.cl.append([-l, v])
            self.cl.append([-v] + ls)
            self._isn[g] = v
        return self._isn[g]

    def cuts(self):
        """cut constraints: for each cut i (after gate i, i = -1..k-2), R_i = nodes (inputs, gates <= i) read by
        gates > i.  (a) |R_i| + #NOT gates after i <= k - i  (fan-in count; all gates used).
        (b) if no NOT gate after i: every pair f(p)=1, f(q)=0 is up-separated by a node of R_i.
        (c) (mode c) every such pair is separated (either direction) by a node of R_i."""
        k, P, nin, f = self.k, self.P, self.nin, self.f
        pairs = [(p, q) for p in range(P) if f >> p & 1 for q in range(P) if not f >> q & 1]
        U = {}  # (g, p, q) -> var: x_g(p) & ~x_g(q)
        D = {}  # (g, p, q) -> var: x_g(p) != x_g(q)
        def Uv(g, p, q):
            key = (g, p, q)
            if key not in U:
                v = self.new(); U[key] = v
                self.cl.append([-v, self.x[g][p]]); self.cl.append([-v, -self.x[g][q]])
            return U[key]
        def Dv(g, p, q):
            key = (g, p, q)
            if key not in D:
                v = self.new(); D[key] = v
                self.cl.append([-v, self.x[g][p], self.x[g][q]]); self.cl.append([-v, -self.x[g][p], -self.x[g][q]])
            return D[key]
        nots = [self.isnot(g) for g in range(k)]
        for i in range(-1, k - 1):
            nodes = list(range(nin + i + 1))
            z = {}
            for v in nodes:
                lits = []
                for p in range(i + 1, k):
                    lits += self.reads[p].get(v, [])
                zv = self.new(); z[v] = zv
                for l in lits:
                    self.cl.append([-l, zv])
                self.cl.append([-zv] + lits)
            after_not = [nots[g] for g in range(i + 1, k)] if self.allow_not else []
            lits = [z[v] for v in nodes] + after_not
            bound = k - i
            if len(lits) > bound:
                e = CardEnc.atmost(lits=lits, bound=bound, top_id=self.nv, encoding=EncType.seqcounter)
                self.nv = max(self.nv, e.nv); self.cl.extend(e.clauses)
            na = None
            if self.allow_not:
                na = self.new()   # na -> some NOT after i ; we need: (no NOT after) -> up-sep, i.e. clause na v ...
                for l in after_not:
                    self.cl.append([-l, na])
                self.cl.append([-na] + after_not)
            for (p, q) in pairs:
                c = [na] if na else []
                c2 = []
                for v in range(nin):
                    tb = self.intab[v]
                    if (tb >> p & 1) and not (tb >> q & 1):
                        c.append(z[v])
                    if (tb >> p & 1) != (tb >> q & 1):
                        c2.append(z[v])
                for g in range(i + 1):
                    w = self.new(); self.cl.append([-w, z[nin + g]]); self.cl.append([-w, Uv(g, p, q)])
                    c.append(w)
                    if self.allow_not:
                        w2 = self.new(); self.cl.append([-w2, z[nin + g]]); self.cl.append([-w2, Dv(g, p, q)])
                        c2.append(w2)
                self.cl.append(c)
                if self.allow_not:
                    self.cl.append(c2)

    def decode(self, model):
        ms = set(l for l in model if l > 0)
        gates = []
        nin = self.nin
        for i in range(self.k):
            if self.enc == 'ssv':
                for (j, kk), sv in self.sel[i].items():
                    if sv in ms:
                        if kk is None:
                            gates.append(('N', j, None))
                        else:
                            gates.append(('O' if self.op[i] in ms else 'A', j, kk))
                        break
            else:
                a = [j for j, v in enumerate(self.av[i]) if v in ms][0]
                if self.nt[i] and self.nt[i] in ms:
                    gates.append(('N', a, None))
                else:
                    b = [j for j, v in enumerate(self.bv[i]) if v in ms][0]
                    gates.append(('O' if self.op[i] in ms else 'A', a, b))
        return gates


def evaluate(r, q, gates):
    P = r * q
    full = (1 << P) - 1
    vals = [sum(1 << (u * q + v) for v in range(q)) for u in range(r)] + \
           [sum(1 << (u * q + v) for u in range(r)) for v in range(q)]
    for op, a, b in gates:
        if op == 'N':
            vals.append(full & ~vals[a])
        elif op == 'A':
            vals.append(vals[a] & vals[b])
        else:
            vals.append(vals[a] | vals[b])
    return vals[-1]


def check_cells(r, q, f, gates, allow_not):
    """independent per-cell evaluation with booleans"""
    for u in range(r):
        for v in range(q):
            val = [i == u for i in range(r)] + [j == v for j in range(q)]
            for op, a, b in gates:
                if op == 'N':
                    assert allow_not
                    val.append(not val[a])
                elif op == 'A':
                    val.append(val[a] and val[b])
                else:
                    val.append(val[a] or val[b])
            if val[-1] != bool(f >> (u * q + v) & 1):
                return False
    return True


def fmt(r, q, gates):
    nm = ['x%d' % i for i in range(r)] + ['y%d' % j for j in range(q)]
    out = []
    for i, (op, a, b) in enumerate(gates):
        g = 'g%d' % i
        if op == 'N':
            out.append('%s=NOT(%s)' % (g, nm[a]))
        else:
            out.append('%s=%s(%s,%s)' % (g, 'AND' if op == 'A' else 'OR', nm[a], nm[b]))
        nm.append(g)
    return ';'.join(out)


def trivial(r, q, f, allow_not):
    P = r * q; full = (1 << P) - 1
    intab = [sum(1 << (u * q + v) for v in range(q)) for u in range(r)] + \
            [sum(1 << (u * q + v) for u in range(r)) for v in range(q)]
    if f in intab:
        return 0, []
    if allow_not and (full & ~f) in intab:
        return 1, [('N', intab.index(full & ~f), None)]
    return None


def solve_level(r, q, f, k, allow_not, enc, sb, solver, autos, stats=None):
    t0 = time.time()
    E = Enc(r, q, f, k, allow_not, enc, sb, autos)
    t1 = time.time()
    with Solver(name=solver, bootstrap_with=E.cl) as S:
        res = S.solve()
        model = S.get_model() if res else None
    t2 = time.time()
    if stats is not None:
        stats.append((k, E.nv, len(E.cl), t1 - t0, t2 - t1, res))
        print('LEVEL k=%d vars=%d clauses=%d enc=%.2fs solve=%.2fs %s' % (k, E.nv, len(E.cl), t1 - t0, t2 - t1,
              'SAT' if res else 'UNSAT'), file=sys.stderr, flush=True)
    if res:
        g = E.decode(model)
        assert len(g) == k
        assert evaluate(r, q, g) == f, 'decoded circuit wrong'
        assert check_cells(r, q, f, g, allow_not), 'cell check failed'
        return g
    return None


def solve(r, q, f, allow_not, kstart=0, kmax=99, enc='ssv', sb=63, solver='cadical195', stats=None):
    """returns (value or None, circuit, lb)"""
    tr = trivial(r, q, f, allow_not)
    if tr:
        return tr[0], tr[1], tr[0]
    autos = automorphisms(r, q, f) if sb & 8 else []
    for k in range(max(kstart, 1), kmax + 1):
        g = solve_level(r, q, f, k, allow_not, enc, sb, solver, autos, stats)
        if g is not None:
            return k, g, k
    return None, None, kmax + 1


if __name__ == '__main__':
    # satx.py gcr|gmr r q hex kstart kmax   |  satx.py c|m perm kstart kmax
    a = sys.argv[1:]
    enc = os.environ.get('ENC', 'ssv'); sb = int(os.environ.get("SB", "63"))
    solver = os.environ.get('SOLVER', 'cadical195')
    if a[0] in ('gcr', 'gmr'):
        r, q, f = int(a[1]), int(a[2]), int(a[3], 16); ks, km = int(a[4]), int(a[5]); allow = a[0] == 'gcr'
    else:
        t = [int(x) for x in a[1].split(',')]; r = q = len(t); f = threshold_grid(t)
        ks, km = int(a[2]), int(a[3]); allow = a[0] == 'c'
    st = []
    T0 = time.time()
    v, g, lb = solve(r, q, f, allow, ks, km, enc, sb, solver, st)
    for s in st:
        print('LEVEL k=%d vars=%d clauses=%d enc=%.2fs solve=%.2fs %s' % (s[0], s[1], s[2], s[3], s[4], 'SAT' if s[5] else 'UNSAT'), flush=True)
    print('RESULT', a[0], r, q, '%x' % f, 'value=%s' % v, 'lb=%d' % lb, 'time=%.2f' % (time.time() - T0),
          fmt(r, q, g) if g else '-')
