# One depth-3 SAT call (CaDiCaL via pysat): d3.py r q hex size t
# prints "OK <gates> <circuit>" (cleaned, verified on all cells) or "UNSAT" or "SKIP"
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import satd3, circ
r, q, h, s, t = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3], 16), int(sys.argv[4]), int(sys.argv[5])
L = r + q
pts = [(u, v) for u in range(r) for v in range(q)]
inval = [[1 if (j < r and u == j) or (j >= r and v == j - r) else 0 for (u, v) in pts] for j in range(L)]
tg = [(h >> i) & 1 for i in range(r * q)]
p = s - 2 * t + 1
if p < 0 or t < 1: print('SKIP'); sys.exit()
res = satd3.solve(inval, tg, p, t)
if not res: print('UNSAT'); sys.exit()
org, terms = res
c = [('O', a, b) for a, b in org]
tn = []
for a, b in terms:
    c.append(('A', a, b)); tn.append(L + len(c) - 1)
cur = tn[0]
for x in tn[1:]:
    c.append(('O', cur, x)); cur = L + len(c) - 1
c = circ.cleanup(c, L)
s2 = circ.tostr(c)
ok, n = circ.check(s2, r, q, h)
assert ok
print('OK', n, s2)
