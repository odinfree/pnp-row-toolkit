import json,collections,sys
from sklearn.tree import DecisionTreeClassifier, export_text
from sklearn.model_selection import cross_val_score
import numpy as np
def feats(r,n):
    A=r['A'];u=r['u'];v=r['v']
    g=[[(A>>(i*n+j))&1 for j in range(n)] for i in range(n)]
    rows=[tuple(x) for x in g]; cols=[tuple(g[i][j] for i in range(n)) for j in range(n)]
    rw=sum(g[u]); cw=sum(g[i][v] for i in range(n))
    twr=sum(1 for i in range(n) if i!=u and rows[i]==rows[u]); twc=sum(1 for j in range(n) if j!=v and cols[j]==cols[v])
    ones=sum(map(sum,g))
    return dict(add=int(r['add']),dr=r['dr'],dc=r['dc'],roww=rw,colw=cw,twin_row=twr,twin_col=twc,ones=ones,
        distinct_r=len(set(rows)),distinct_c=len(set(cols)),kA=r['kA'])
out=[]
for n,f in [(3,'an3.json'),(4,'an4.json')]:
    d=json.load(open(f))
    by=collections.defaultdict(dict)
    for r in d:
        if r['stA']!='complete' or r['stB']!='complete': continue
        by[(r['A'],r['u'],r['v'])][r['kind']]=r
    for kind in ['c','m']:
        X=[];y=[];names=None
        for k,dd in by.items():
            if kind not in dd: continue
            r=dd[kind];fe=feats(r,n);names=list(fe);X.append(list(fe.values()));y.append(int(r['rw_cost']>=5))
        X=np.array(X);y=np.array(y)
        clf=DecisionTreeClassifier(max_depth=3,min_samples_leaf=20)
        sc=cross_val_score(clf,X,y,cv=5).mean();clf.fit(X,y)
        out.append(f"== {n}x{n} kind={kind} target: global rewrite (edit>=5)  N={len(y)} base rate={y.mean():.2f} tree acc={sc:.2f} (majority {max(y.mean(),1-y.mean()):.2f})")
        out.append(export_text(clf,feature_names=names))
    # gap change
    X=[];y=[]
    for k,dd in by.items():
        if 'c' in dd and 'm' in dd:
            rc,rm=dd['c'],dd['m']
            dg=(rm['kB']-rm['kA'])-(rc['kB']-rc['kA'])
            fe=feats(rc,n);names=list(fe);X.append(list(fe.values()));y.append(int(np.sign(dg)))
    X=np.array(X);y=np.array(y)
    clf=DecisionTreeClassifier(max_depth=3,min_samples_leaf=20);sc=cross_val_score(clf,X,y,cv=5).mean();clf.fit(X,y)
    vals,cnt=np.unique(y,return_counts=True)
    out.append(f"== {n}x{n} target: sign of gap change  N={len(y)} dist={dict(zip(vals.tolist(),cnt.tolist()))} tree acc={sc:.2f} (majority {cnt.max()/cnt.sum():.2f})")
    out.append(export_text(clf,feature_names=names))
open('learn.out','w').write('\n'.join(out));print('\n'.join(out))
