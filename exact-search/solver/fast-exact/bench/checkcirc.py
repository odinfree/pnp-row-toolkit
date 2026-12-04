"""Independent re-check of circuits printed by the exact solver (g0=AND(x1,y1);g1=NOT(g0);...).
usage: checkcirc.py <out files...>   (lines 'ONE ...' of modes c/m (threshold perm) and gcr/gmr)"""
import sys, re
def thr(t):
    n=len(t); a=0
    for u in range(n):
        for v in range(n):
            if sum(1 for i in range(u+1) if t[i]<=v)%2: a|=1<<(u*n+v)
    return a
def check(circ, r, q, h, allow_not):
    gates=circ.split(';'); bad=0
    for u in range(r):
        for v in range(q):
            val={}
            for i in range(r): val['x%d'%i]=(i==u)
            for j in range(q): val['y%d'%j]=(j==v)
            last=None
            for g in gates:
                m=re.match(r'(g\d+)=(AND|OR|NOT)\(([^)]*)\)$', g); name,op,args=m.groups(); a=args.split(',')
                if op=='NOT':
                    assert allow_not; x=not val[a[0]]
                elif op=='AND': x=val[a[0]] and val[a[1]]
                else: x=val[a[0]] or val[a[1]]
                val[name]=x; last=x
            if bool(last)!=bool(h>>(u*q+v)&1): bad+=1
    return bad==0, len(gates)
n=0
for fn in sys.argv[1:]:
    for l in open(fn):
        f=l.rstrip('\n').split('\t')
        if not f or f[0]!='ONE': continue
        if f[1] in ('c','m'):
            t=[int(x) for x in f[3].split(',')]; r=q=len(t); h=thr(t); circ=f[7]; size=f[5]; allow=f[1]=='c'
        else:
            r,q=map(int,f[2].split('x')); h=int(f[3],16); circ=f[9]; size=f[6]; allow=f[1]=='gcr'
        if circ=='-': continue
        ok,ng=check(circ,r,q,h,allow); n+=1
        print(fn.split('/')[-2:], ok, ng, size); assert ok and str(ng)==size
print('checked', n, 'circuits, all OK')
