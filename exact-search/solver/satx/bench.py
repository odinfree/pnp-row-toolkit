import sys
import os
import re
import json
import time
import subprocess
import argparse
from concurrent.futures import ProcessPoolExecutor, as_completed

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import satx

LV = re.compile(r'^\s+([cm]) k=(\d+) -> (\w+) \(([\d.]+)s, (\d+) nodes\)')
EX = None


def search(r, q, hexs, kind, lim, kmax=None):
    env = dict(os.environ, VERBOSE='1', UBLIM='0')
    if kmax:
        env['KMAX'] = str(kmax)
    t0 = time.time()
    p = subprocess.run([EX, 'gcr' if kind == 'c' else 'gmr', str(r), str(q), hexs, str(lim), '0'], capture_output=True, text=True, env=env)
    levels = []
    for line in p.stderr.splitlines():
        mm = LV.match(line)
        if mm:
            levels.append(dict(k=int(mm[2]), res=mm[3], secs=float(mm[4]), nodes=int(mm[5])))
    one = [line for line in p.stdout.splitlines() if line.startswith('ONE')]
    return dict(levels=levels, out=one[0] if one else None, wall=round(time.time() - t0, 3))


def job(j):
    r, q, hexs, kind = j['r'], j['q'], j['hex'], j['kind']
    res = dict(j)
    res['search'] = search(r, q, hexs, kind, j['lim_search'], j.get('kmax'))
    g = satx.Grid(r, q, hexs)
    for enc in j['encs']:
        res['sat_' + enc] = satx.minsize(g, kind, enc, kmax=j.get('kmax') or 40, limit=j['lim_sat'])
    return res


def main():
    global EX
    ap = argparse.ArgumentParser()
    ap.add_argument('jobs')
    ap.add_argument('out')
    ap.add_argument('--exact', required=True)
    ap.add_argument('--procs', type=int, default=20)
    a = ap.parse_args()
    EX = a.exact
    jobs = [json.loads(line) for line in open(a.jobs) if line.strip()]
    done = set()
    if os.path.exists(a.out):
        for line in open(a.out):
            d = json.loads(line)
            done.add((d['hex'], d['kind'], d.get('kmax')))
    jobs = [j for j in jobs if (j['hex'], j['kind'], j.get('kmax')) not in done]
    jobs.sort(key=lambda j: -j['lim_sat'])
    with ProcessPoolExecutor(a.procs) as pool, open(a.out, 'a') as f:
        for fut in as_completed([pool.submit(job, j) for j in jobs]):
            res = fut.result()
            f.write(json.dumps(res) + '\n')
            f.flush()
            print(res['hex'], res['kind'], 'done', flush=True)


if __name__ == '__main__':
    main()

