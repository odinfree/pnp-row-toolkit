"""Circuit utilities. Format: gates 'A a,b' / 'O a,b' / 'N a' written as tokens 'Aa,b', 'Oa,b', 'Na'.
Nodes 0..r-1 = x_u (row u), r..r+q-1 = y_v (column v), then gates in order; last gate = output.
A grid is an int, bit u*q+v = cell (u,v). Evaluation is on the one-hot promise: x_u=1 iff row u, y_v=1 iff column v."""

def parse(s):
    out = []
    for t in s.split():
        if t[0] == 'N':
            a = int(t[1:]); out.append(('N', a, a))
        else:
            a, b = t[1:].split(','); out.append((t[0], int(a), int(b)))
    return out

def tostr(c):
    return ' '.join(('N%d' % a) if op == 'N' else '%s%d,%d' % (op, a, b) for op, a, b in c)

def check(s, r, q, h, monotone=True):
    """Independent cell-by-cell check of circuit string s against grid h. Returns (ok, ngates)."""
    c = parse(s) if isinstance(s, str) else s
    if not c:
        return False, 0
    L = r + q
    for op, a, b in c:
        if op not in 'AON' or (monotone and op == 'N'):
            return False, len(c)
    for i, (op, a, b) in enumerate(c):
        if not (0 <= a < L + i and 0 <= b < L + i):
            return False, len(c)
    for u in range(r):
        for v in range(q):
            val = [1 if i == u else 0 for i in range(r)] + [1 if j == v else 0 for j in range(q)]
            for op, a, b in c:
                if op == 'A': val.append(val[a] & val[b])
                elif op == 'O': val.append(val[a] | val[b])
                else: val.append(1 - val[a])
            if val[-1] != (h >> (u * q + v)) & 1:
                return False, len(c)
    return True, len(c)

def cleanup(c, L):
    """remove buffers (a==b for A/O), duplicate gates, dead gates; renumber. Output = last gate."""
    if not c: return c
    rep = list(range(L + len(c)))
    key = {}
    for i, (op, a, b) in enumerate(c):
        n = L + i; a = rep[a]; b = rep[b]
        if a > b: a, b = b, a
        if a == b and op != 'N': rep[n] = a; continue
        k = (op, a, b)
        if k in key: rep[n] = key[k]; continue
        key[k] = n
    out = rep[L + len(c) - 1]
    if out < L: return None
    canon = {}
    for i, (op, a, b) in enumerate(c):
        n = L + i
        if rep[n] == n:
            aa, bb = rep[a], rep[b]
            canon[n] = (op, min(aa, bb), max(aa, bb))
    live = set([out]); stack = [out]
    while stack:
        n = stack.pop()
        if n < L: continue
        op, a, b = canon[n]
        for m in (a, b):
            if m >= L and m not in live: live.add(m); stack.append(m)
    mp = {i: i for i in range(L)}
    res = []
    for n in sorted(live):
        op, a, b = canon[n]
        mp[n] = L + len(res)
        res.append((op, mp[a], mp[b]))
    return res
