import json
import sys
import random

random.seed(1204)
res = [json.loads(line) for line in open(sys.argv[1])]
want = {
    'm': [('complete', '8', 2), ('complete', '9', 2), ('complete', '10', 3), ('complete', '11', 3), ('complete', '12', 3),
          ('timeout', '12', 2), ('timeout_nok', '>=12', 2), ('timeout_nok', '>=13', 3)],
    'c': [('complete', '7', 2), ('complete', '8', 3), ('complete', '9', 3), ('complete', '10', 3),
          ('timeout', '9', 2), ('timeout', '10', 2), ('timeout_nok', '>=10', 3), ('timeout_nok', '>=11', 2)],
}
jobs = []
for kind, specs in want.items():
    for st, k, cnt in specs:
        pool = sorted((d for d in res if d['kind'] == kind and d['status'] == st and d['k'] == k), key=lambda d: d['secs'])
        if st == 'complete' and len(pool) > cnt:
            idx = [int(i * (len(pool) - 1) / (cnt - 1)) for i in range(cnt)] if cnt > 1 else [len(pool) // 2]
            pick = [pool[i] for i in idx]
        else:
            pick = random.sample(pool, min(cnt, len(pool)))
        for d in pick:
            jobs.append(dict(set='bench5', r=5, q=5, hex=d['grid'], kind=kind, flip_status=st, flip_k=k, flip_secs=d['secs'],
                             lim_search=300, lim_sat=300, encs=['b', 'a']))
for hexs, r, q, kmax, note in [('1ecd567', 5, 5, 10, 'c<=10 refuted 36-40 s'), ('1cd5567', 5, 5, 10, 'c<=10 refuted 36-40 s'),
                               ('34a9e647', 5, 6, 11, 'c<=11 refuted 137 s'), ('eae7d5343', 6, 6, 12, 'c k=12 refuted 627 s')]:
    jobs.append(dict(set='named', r=r, q=q, hex=hexs, kind='c', kmax=kmax, note=note, lim_search=900, lim_sat=1800, encs=['b']))
for j in jobs:
    print(json.dumps(j))

