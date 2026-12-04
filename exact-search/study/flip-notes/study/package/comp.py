"""composition test on node-level rewrite distance (kept or perturbed-by-flipped-cell matching)."""
import sys, json, random
import numpy as np
from fl import *
from an import load, Grids, setmat

def dmat(SA, SB, e):
    U = set().union(*SA, *SB) | set(t ^ e for s in SA for t in s)
    idx = {t: i for i, t in enumerate(U)}
    MA = setmat(SA, idx).astype(np.int32); MB = setmat(SB, idx).astype(np.int32)
    MAx = MA.copy()
    for i, s in enumerate(SA):
        for t in s: MAx[i, idx[t ^ e]] = 1
    Ox = MAx @ MB.T
    la = MA.sum(1); lb = MB.sum(1)
    return (lb[None, :] - np.minimum(Ox, lb[None, :])) + (la[:, None] - np.minimum(Ox, la[:, None]))

n = int(sys.argv[1]); G = Grids(n, load(sys.argv[2])); N = int(sys.argv[3]); random.seed(1)
bases = sorted(set(g for g, k in G.R))
res = {'c': [0, 0, 0], 'm': [0, 0, 0]}
for it in range(N):
    A = random.choice(bases); c1, c2 = random.sample(range(n * n), 2)
    e1, e2 = 1 << c1, 1 << c2
    for kind in 'cm':
        a, b, c = G.get(A, kind), G.get(A ^ e1, kind), G.get(A ^ e1 ^ e2, kind)
        if None in (a['k'], b['k'], c['k']): continue
        SA = [frozenset(x) for x in a['circs']]; SB = [frozenset(x) for x in b['circs']]; SC = [frozenset(x) for x in c['circs']]
        if not SA[0] or not SB[0] or not SC[0]: continue
        D1 = dmat(SA, SB, e1).min(0); D2 = dmat(SB, SC, e2).min(1)
        ok = (D1 + D2).min() == D1.min() + D2.min()
        res[kind][0] += 1; res[kind][1] += int(ok)
        res[kind][2] += int((D1 + D2).min() - D1.min() - D2.min())
print(json.dumps(res))
