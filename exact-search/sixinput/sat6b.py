"""Exact synthesis, n-input table, AND/OR/NOT fan-in 2, exactly k gates, optional NOTMAX and DEPTH.
usage: sat6b.py n table_dec k secs  (env NOTMAX, DEPTH, SB)"""
import sys, os, time, threading
sys.path.insert(0, __import__('os').path.dirname(__file__))
import satx
from pysat.solvers import Solver
from pysat.card import CardEnc, EncType

class EncN(satx.Enc):
    def __init__(self, n, f, k, sb=55, notmax=None, depth=None):
        self.r, self.q, self.f, self.k, self.allow_not = 1, 1 << n, f, k, True
        P = 1 << n; self.P = P; self.nin = n
        self.intab = [sum(1 << t for t in range(P) if t >> i & 1) for i in range(n)]
        self.nv = 0; self.cl = []
        self.x = [[self.new() for t in range(P)] for i in range(k)]
        self.enc = 'ssv'; self.build_ssv(); self.common(sb, [])
        if notmax is not None:
            lits = [self.isnot(g) for g in range(k)]
            cnf = CardEnc.atmost(lits=lits, bound=notmax, top_id=self.nv, encoding=EncType.seqcounter)
            self.cl += cnf.clauses; self.nv = max(self.nv, cnf.nv)
        if depth is not None:
            D = depth
            dv = [[None] + [self.new() for l in range(1, D + 1)] for i in range(k)]  # dv[i][l]: depth(gate i) <= l
            for i in range(k):
                for l in range(1, D):
                    self.cl.append([-dv[i][l], dv[i][l + 1]])
                for (j, kk), sv in self.sel[i].items():
                    for op in (j, kk):
                        if op is None or op < n: continue
                        g = op - n
                        for l in range(1, D + 1):
                            if l - 1 == 0: self.cl.append([-sv, -dv[i][l]])
                            else: self.cl.append([-sv, -dv[i][l], dv[g][l - 1]])
            self.cl.append([dv[k - 1][D]])

def ev(n, gates, t):
    val = [bool(t >> i & 1) for i in range(n)]; dep = [0] * n
    for op, a, b in gates:
        val.append((not val[a]) if op == 'N' else (val[a] and val[b]) if op == 'A' else (val[a] or val[b]))
        dep.append(1 + (dep[a] if op == 'N' else max(dep[a], dep[b])))
    return val[-1], dep[-1]

def fmt(n, gates):
    nm = ['x%d' % i for i in range(n)]; out = []
    for i, (op, a, b) in enumerate(gates):
        out.append('g%d=%s' % (i, 'NOT(%s)' % nm[a] if op == 'N' else '%s(%s,%s)' % ('AND' if op == 'A' else 'OR', nm[a], nm[b])))
        nm.append('g%d' % i)
    return ';'.join(out)

n, f, k, secs = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4])
nm = os.environ.get('NOTMAX'); dp = os.environ.get('DEPTH')
nm = int(nm) if nm else None; dp = int(dp) if dp else None
sb = int(os.environ.get('SB', '55'))
t0 = time.time(); E = EncN(n, f, k, sb, nm, dp); t1 = time.time()
with Solver(name='cadical195', bootstrap_with=E.cl) as S:
    tm = threading.Timer(secs, lambda: S.interrupt()); tm.start()
    res = S.solve_limited(expect_interrupt=True); tm.cancel()
    model = S.get_model() if res else None
t2 = time.time()
if res:
    g = E.decode(model)
    ok = all(ev(n, g, t)[0] == bool(f >> t & 1) for t in range(1 << n))
    nots = sum(1 for x in g if x[0] == 'N'); d = ev(n, g, 0)[1]
    ok = ok and len(g) == k and (nm is None or nots <= nm) and (dp is None or d <= dp)
    print('SAT' if ok else 'BADCHECK', n, f, k, 'notmax=%s depth=%s' % (nm, dp), 'solve=%.1f nots=%d dep=%d' % (t2 - t1, nots, d), fmt(n, g), flush=True)
else:
    print('UNSAT' if res is False else 'TIMEOUT', n, f, k, 'notmax=%s depth=%s' % (nm, dp), 'solve=%.1f' % (t2 - t1), flush=True)
