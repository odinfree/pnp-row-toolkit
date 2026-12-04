import subprocess, os
SC = os.path.dirname(os.path.abspath(__file__))
ENUM = os.path.join(SC, 'package/target/release/flipenum')
BRUTE = os.path.join(SC, 'brute/target/release/brute')

def inputs(n):
    t = [((1 << n) - 1) << (u * n) for u in range(n)]
    for v in range(n):
        m = 0
        for u in range(n): m |= 1 << (u * n + v)
        t.append(m)
    return t

def parse(n, s):
    gates = []
    for tok in s.split():
        op = 'AON'.index(tok[0]); args = [int(a) for a in tok[1:].split(',')]
        gates.append((op, args))
    return gates

def tables(n, gates):
    mask = (1 << n * n) - 1
    t = inputs(n)
    for op, args in gates:
        if op == 2: t.append(~t[args[0]] & mask)
        elif op == 0:
            x = mask
            for a in args: x &= t[a]
            t.append(x)
        else:
            x = 0
            for a in args: x |= t[a]
            t.append(x)
    return t

def normal(n, gates):
    """merge fan-out-1 gates into a same-op reader; return dict table -> (op, frozenset(operand tables))"""
    t = tables(n, gates); ninp = 2 * n
    fo = [0] * len(t); reader = [None] * len(t)
    for g, (op, args) in enumerate(gates):
        for a in set(args):
            fo[a] += 1; reader[a] = ninp + g
    def op_of(j): return gates[j - ninp][0] if j >= ninp else 3
    merged = set(j for j in range(ninp, len(t) - 1) if fo[j] == 1 and op_of(j) in (0, 1) and op_of(reader[j]) == op_of(j))
    def expand(j, op):
        out = []
        for a in gates[j - ninp][1]:
            if a in merged and op_of(a) == op: out += expand(a, op)
            else: out.append(a)
        return out
    res = {}
    for j in range(ninp, len(t)):
        if j in merged: continue
        op = op_of(j)
        args = gates[j - ninp][1] if op == 2 else expand(j, op)
        res[t[j]] = (op, frozenset(t[a] for a in args))
    return res, t[-1] if len(t) > ninp else None

def key(nf):
    return frozenset((tb, op, args) for tb, (op, args) in nf.items())

def run_enum(n, target, kind, lim, cap, kstart=0):
    out = subprocess.run([ENUM, 'enum', str(n), '%x' % target, kind, str(lim), str(cap), str(kstart)], capture_output=True, text=True, check=True).stdout
    lines = out.strip('\n').split('\n')
    h = lines[0].split('\t')
    k = h[4]; status = h[5]; secs = float(h[7])
    circs = []
    for l in lines[1:]:
        assert l.startswith('C\t')
        circs.append(l[2:])
    return dict(k=k, status=status, secs=secs, circs=circs)

def run_brute(n, target, kind, kmax):
    out = subprocess.run([BRUTE, str(n), '%x' % target, kind, str(kmax)], capture_output=True, text=True, check=True).stdout
    lines = out.strip('\n').split('\n')
    h = lines[0].split('\t')
    return dict(k=h[1], circs=[l[2:] for l in lines[1:]])

from itertools import permutations
def grid_rows(n, g): return [(g >> (u * n)) & ((1 << n) - 1) for u in range(n)]
def canon(n, g):
    """returns (rep, cellmap) with cellmap[cell of g] = cell of rep (rep = canonical under row/col perms + transpose)"""
    best = None
    for tr in (0, 1):
        for cp in permutations(range(n)):
            # h[u][j] = g'[u][cp[j]] where g' = g or transpose
            rows = []
            for u in range(n):
                r = 0
                for j in range(n):
                    a, b = (u, cp[j]) if not tr else (cp[j], u)
                    if g >> (a * n + b) & 1: r |= 1 << j
                rows.append((r, u))
            rows.sort()
            h = 0
            for i, (r, u) in enumerate(rows): h |= r << (i * n)
            if best is None or h < best[0]:
                best = (h, tr, cp, [u for r, u in rows])
    h, tr, cp, order = best
    # rep cell (i,j) = g' cell (order[i], cp[j])
    inv_row = {order[i]: i for i in range(n)}; inv_col = {cp[j]: j for j in range(n)}
    cellmap = [0] * (n * n)
    for a in range(n):
        for b in range(n):
            u, v = (a, b) if not tr else (b, a)   # g cell (a,b) = g' cell (u,v)
            cellmap[a * n + b] = inv_row[u] * n + inv_col[v]
    return h, cellmap

def maptab(t, cellmap):
    r = 0
    for c, rc in enumerate(cellmap):
        if t >> rc & 1: r |= 1 << c
    return r
