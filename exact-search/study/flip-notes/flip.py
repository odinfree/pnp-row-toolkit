import itertools,sys,collections
D='data/exact/'  # exact-value tables (not included here)
def load(f):
    t={}
    for l in open(D+f):
        p=l.rstrip('\n').split('\t')
        import re
        if not (p[4].startswith('m=') and p[5].startswith('c=')): t[p[1]]='X';continue
        m=int(p[4][2:]);c=int(p[5][2:]);t[p[1]]=(m,c)
    return t
def run(r,q,f,transpose):
    tab=load(f)
    rp=list(itertools.permutations(range(r)));cp=list(itertools.permutations(range(q)))
    def key(g):
        best=None
        cands=[g]
        if transpose and r==q: cands.append(tuple(tuple(g[i][j] for i in range(r)) for j in range(q)))
        for h in cands:
            for P in rp:
                rows=[h[i] for i in P]
                for Q in cp:
                    s='/'.join(''.join(str(row[j]) for j in Q) for row in rows)
                    if best is None or s<best: best=s
        return best
    # simpler: find canonical used by table: test membership of candidate keys
    cache={}
    def look(g):
        if g in cache: return cache[g]
        cands=[g]
        if transpose and r==q: cands.append(tuple(tuple(g[i][j] for i in range(r)) for j in range(q)))
        res=None
        for h in cands:
            for P in rp:
                rows=[h[i] for i in P]
                for Q in cp:
                    s='/'.join(''.join(str(row[j]) for j in Q) for row in rows)
                    if s in tab: res=tab[s];break
                if res:break
            if res:break
        cache[g]=res;return res
    stats=collections.Counter();dg=collections.Counter();miss=0
    add=collections.Counter();rem=collections.Counter()
    for bits in range(1<<(r*q)):
        g=tuple(tuple((bits>>(i*q+j))&1 for j in range(q)) for i in range(r))
        a=look(g)
        if a is None: miss+=1;continue
        for i in range(r):
            for j in range(q):
                if g[i][j]==0:
                    h=[list(x) for x in g];h[i][j]=1;h=tuple(tuple(x) for x in h)
                    b=look(h)
                    if b is None: continue
                    if a=='X' or b=='X': stats['inexact']+=1;continue
                    add[(b[0]-a[0],b[1]-a[1])]+=1
                    dg[(b[0]-b[1])-(a[0]-a[1])]+=1
    print(r,q,'missing',miss)
    print('add-a-1 (dm,dc):',sorted(add.items()))
    print('d gap:',sorted(dg.items()))
    gaps=collections.Counter()
    for k,v in tab.items():
        if v!='X': gaps[v[0]-v[1]]+=1
    print('inexact flips',stats['inexact'])
    print('gap histogram classes',sorted(gaps.items()))
run(*map(int,sys.argv[1:3]),sys.argv[3],int(sys.argv[4]))
