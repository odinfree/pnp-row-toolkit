"""Restricted exact search: OR gates (any depth), then t AND terms of two nodes each, then the OR of the terms.
Total gates p + t + (t-1).  solve(inval,tgt,p,t) -> (orgates, terms) or None."""
import os
from pysat.solvers import Solver
# D3_SOLVER: any python-sat solver name. Default kissat404 (fastest on the six3 d3 calls, see notes);
# falls back to cadical153 (the old default) if this python-sat build has no kissat.
SOLVER=os.environ.get('D3_SOLVER','kissat404')
def solve(inval,tgt,p,t,symm=True):
    nin=len(inval); P=len(tgt); cnt=[0]
    def nv():
        cnt[0]+=1; return cnt[0]
    cl=[]
    val=[[nv() for q in range(P)] for i in range(p)]
    sA=[]; sB=[]
    for i in range(p):
        ns=nin+i
        a=[nv() for j in range(ns)]; b=[nv() for j in range(ns)]; sA.append(a); sB.append(b)
        cl.append(a[:]); cl.append(b[:])
        for j in range(ns):
            for k in range(j+1,ns): cl.append([-a[j],-a[k]]); cl.append([-b[j],-b[k]])
            for k in range(0,j+1): cl.append([-a[j],-b[k]])
        for q in range(P):
            x=val[i][q]
            for j in range(ns):
                if j<nin:
                    if inval[j][q]: cl.append([-a[j],x]); cl.append([-b[j],x])
                else:
                    w=val[j-nin][q]; cl.append([-a[j],-w,x]); cl.append([-b[j],-w,x])
            # x -> A or B : x implies some selected input is 1
            A=nv(); B=nv()
            for j in range(ns):
                if j<nin:
                    if not inval[j][q]: cl.append([-a[j],-A]); cl.append([-b[j],-B])
                else:
                    w=val[j-nin][q]; cl.append([-a[j],-A,w]); cl.append([-b[j],-B,w])
            cl.append([-x,A,B])
    tA=[]; tB=[]; tv=[[nv() for q in range(P)] for i in range(t)]
    ns=nin+p
    for i in range(t):
        a=[nv() for j in range(ns)]; b=[nv() for j in range(ns)]; tA.append(a); tB.append(b)
        cl.append(a[:]); cl.append(b[:])
        for j in range(ns):
            for k in range(j+1,ns): cl.append([-a[j],-a[k]]); cl.append([-b[j],-b[k]])
            for k in range(0,j): cl.append([-a[j],-b[k]])
        for q in range(P):
            x=tv[i][q]; A=nv(); B=nv()
            for j in range(ns):
                if j<nin:
                    lit=1 if inval[j][q] else -1
                    cl.append([-a[j],A*lit]); cl.append([-b[j],B*lit])
                else:
                    w=val[j-nin][q]
                    cl.append([-a[j],-A,w]); cl.append([-a[j],A,-w]); cl.append([-b[j],-B,w]); cl.append([-b[j],B,-w])
            cl.append([-x,A]); cl.append([-x,B]); cl.append([x,-A,-B])
    if symm:
        for i in range(t-1):
            for j in range(ns):
                cl.append([-tA[i+1][j]]+[tA[i][k] for k in range(j+1)])
        for i in range(p):
            n=nin+i
            cl.append([sA[k][n] for k in range(i+1,p)]+[sB[k][n] for k in range(i+1,p)]+[tA[k][n] for k in range(t)]+[tB[k][n] for k in range(t)])
    for q in range(P):
        if tgt[q]: cl.append([tv[i][q] for i in range(t)])
        else:
            for i in range(t): cl.append([-tv[i][q]])
    try:
        S=Solver(name=SOLVER,bootstrap_with=cl)
    except Exception:
        S=Solver(name='cadical153',bootstrap_with=cl)
    if not S.solve(): S.delete(); return None
    m=set(l for l in S.get_model() if l>0); S.delete()
    org=[]
    for i in range(p):
        ns=nin+i; org.append(([j for j in range(ns) if sA[i][j] in m][0],[j for j in range(ns) if sB[i][j] in m][0]))
    terms=[([j for j in range(nin+p) if tA[i][j] in m][0],[j for j in range(nin+p) if tB[i][j] in m][0]) for i in range(t)]
    return org,terms
def evaluate(org,terms,vals):
    v=list(vals)
    for a,b in org: v.append(v[a] or v[b])
    return int(any(v[a] and v[b] for a,b in terms))
