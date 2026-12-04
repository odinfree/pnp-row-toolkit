#!/usr/bin/env python3
"""Run the exact enumerator on a list of grids (one hex per line, canonical reps) for both kinds.
Usage: driver.py N GRIDFILE OUT.jsonl [--lim 20] [--cap 5000] [--part I --nparts P]
Resumable: grids already present in OUT are skipped. Pure Python 3, no extra modules."""
import sys, json, subprocess, os, argparse, time
ap = argparse.ArgumentParser()
ap.add_argument('n', type=int); ap.add_argument('grids'); ap.add_argument('out')
ap.add_argument('--lim', type=float, default=20); ap.add_argument('--cap', type=int, default=5000)
ap.add_argument('--kinds', default='cm'); ap.add_argument('--part', type=int, default=0); ap.add_argument('--nparts', type=int, default=1)
ap.add_argument('--bin', default=os.path.join(os.path.dirname(os.path.abspath(__file__)), 'target/release/flipenum'))
a = ap.parse_args()
grids = [l.split()[0] for l in open(a.grids) if l.strip() and not l.startswith('#')]
done = set()
if os.path.exists(a.out):
    for l in open(a.out):
        try: d = json.loads(l); done.add((d['grid'], d['kind']))
        except Exception: pass
f = open(a.out, 'a')
for i, g in enumerate(grids):
    if i % a.nparts != a.part: continue
    kc = 0
    for kind in a.kinds:
        if (g, kind) in done: continue
        t0 = time.time()
        out = subprocess.run([a.bin, 'enum', str(a.n), g, kind, str(a.lim), str(a.cap), str(kc)], capture_output=True, text=True).stdout
        lines = out.strip('\n').split('\n')
        h = lines[0].split('\t')
        if len(h) < 8:
            rec = dict(n=a.n, grid=g, kind=kind, k=None, status='error', secs=time.time() - t0, circs=[])
        else:
            rec = dict(n=a.n, grid=g, kind=kind, k=h[4], status=h[5], secs=float(h[7]), circs=[l[2:] for l in lines[1:]])
        if kind == 'c' and rec['k'] and not rec['k'].startswith('>'): kc = int(rec['k'])
        f.write(json.dumps(rec) + '\n'); f.flush()
    if kc == 0:  # c was already done in a previous run: recover kc for the m start
        pass
