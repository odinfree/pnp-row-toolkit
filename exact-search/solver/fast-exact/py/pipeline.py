#!/usr/bin/env python3
"""Resumable driver: try to settle claim U on reduced r x q classes.

Settle rule (proved, see README): a twin-free r x q grid (r, q >= 3) satisfies U if
    m_UB <= max(2(r+q)-5, c_LB + r+q-5).
thr = 2(r+q)-5 (19 for 6x6, 17 for 5x6, 15 for 5x5).  A grid left at m_UB = thr+1 is settled if every
AND/OR/NOT circuit with <= r+q gates is refuted (c_LB = r+q+1).

Stages per class:
  A  CGP (monotone) 3 s, stop at thr                     -> settled-by-ub if m_UB <= thr
  B  depth-3 SAT at size thr, several t in parallel      -> settled-by-ub
  C  d3 seeds at thr+1, thr+2; seeded CGP 20 s          -> settled-by-ub; also gives m_UB = thr+1 certificates
  C' NOT-circuit CGP (c_UB), only for grids still open   -> if c_UB <= r+q, stage D cannot succeed
  --- pass 2 (inline, or later with --only-d after a --no-d run) ---
  B2 depth-3 SAT at thr, t = 3 and 4, 120 s each         -> settled-by-ub
  D' if m_UB = thr+2: d3 at thr+1 (gives the certificate for D)
  D  exact c refutation of k <= r+q (exact solver), only if m_UB = thr+1 and no c_UB <= r+q known
                                                          -> settled-by-c_lb
Every certificate circuit is re-checked on all cells (circ.check) before it is written.
Output: one JSON line per class in <out>/<shape>.p<part>of<nparts>.jsonl. Rerunning skips done classes.

usage: pipeline.py --shape 6x6 --classes cls6x6.txt --out OUT --cores 20 [--part 0 --nparts 1]
                   [--sample N --seed S --exclude FILE] [--b-secs 45] [--d-secs 3600] ...
"""
import argparse, json, os, random, subprocess, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import circ
from d3par import run_d3

ROOT = os.path.dirname(HERE)
CGP = os.environ.get('CGP_BIN', os.path.join(ROOT, 'rust', 'cgp', 'target', 'release', 'cgp'))
EXACT = os.environ.get('EXACT_BIN', os.path.join(ROOT, 'rust', 'exact', 'target', 'release', 'exact'))


def parse_args():
    ap = argparse.ArgumentParser()
    ap.add_argument('--shape', required=True)            # e.g. 6x6, 5x6, 5x5
    ap.add_argument('--classes', required=True)          # lines "hex kind"
    ap.add_argument('--out', required=True)
    ap.add_argument('--cores', type=int, default=os.cpu_count())
    ap.add_argument('--part', type=int, default=0)
    ap.add_argument('--nparts', type=int, default=1)
    ap.add_argument('--sample', type=int, default=0)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--exclude', default=None)
    ap.add_argument('--a-secs', type=float, default=3.0)
    ap.add_argument('--b-secs', type=float, default=None)   # default by shape
    ap.add_argument('--b-tlist', default=None)
    ap.add_argument('--b-par', type=int, default=3)
    ap.add_argument('--c-seed-secs', type=float, default=8.0)
    ap.add_argument('--c-secs', type=float, default=20.0)
    ap.add_argument('--cnot-secs', type=float, default=10.0)
    ap.add_argument('--d-secs', type=float, default=3600.0)
    ap.add_argument('--d-first-secs', type=float, default=0.0)  # >0: in pass 2 try stage D (with this cap) before B2
    ap.add_argument('--d-threads', type=int, default=1)    # threads per exact-solver call (stage D); takes that many core slots
    ap.add_argument('--b2-secs', type=float, default=120.0)   # pass-2 long d3 calls (t = 3, 4)
    ap.add_argument('--no-d', action='store_true')        # skip stage D (run it later with --only-d)
    ap.add_argument('--only-d', action='store_true')      # second pass: stage D on open classes with m_UB = thr+1
    ap.add_argument('--max-residue', type=int, default=0)   # validation only: run B-D on the first N residue classes
    return ap.parse_args()


def defaults(r, q):
    # B caps: 6x6 successes took up to about 60 s (checked on the residue); 5x5 up to about 10 s
    if r * q >= 36: return 45.0, [3, 4, 5, 2, 6, 7]
    if r * q >= 30: return 30.0, [3, 4, 5, 2, 6]
    return 15.0, [4, 3, 5, 2, 6]


class Ctx:
    pass


def run1(cmd, timeout, env=None):
    t0 = time.time()
    try:
        o = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, env=env).stdout
    except subprocess.TimeoutExpired as e:
        o = e.stdout.decode() if isinstance(e.stdout, bytes) else (e.stdout or '')
    return o, time.time() - t0


def cgp_one(X, mode, h, secs, stop, seeds=None, seed=1):
    """single-thread CGP on one grid; seeds = list of circuit strings. returns (size, circuit, core_s)"""
    with tempfile.TemporaryDirectory(dir=X.tmp) as d:
        lf = os.path.join(d, 'l'); open(lf, 'w').write('%x\n' % h)
        env = dict(os.environ)
        if seeds:
            sf = os.path.join(d, 's')
            with open(sf, 'w') as f:
                for s in seeds: f.write('%x\t%s\n' % (h, s))
            env['SEEDS'] = sf
        X.sem.acquire()
        try:
            o, el = run1([CGP, mode, str(X.r), str(X.q), lf, str(secs), str(stop), '0', '1', str(seed)], secs + 30, env)
        finally:
            X.sem.release()
    for line in o.splitlines():
        f = line.split('\t')
        if len(f) >= 4 and f[3].strip():
            return int(f[1]), f[3].strip(), el
    return None, None, el


def exact_refute(X, h, kmax, secs):
    """refute all AND/OR/NOT circuits with <= kmax gates. returns (status, lb, circuit_or_None, line, core_s)"""
    env = dict(os.environ); env['KMAX'] = str(kmax); env['UBLIM'] = '0'
    nt = getattr(X, 'd_threads', 1); env['THREADS'] = str(nt)
    with X.dlock:     # take nt core slots at once (the lock avoids two calls each holding a part)
        for _ in range(nt): X.sem.acquire()
    try:
        o, el = run1([EXACT, 'gcr', str(X.r), str(X.q), '%x' % h, str(secs), '0'], secs + 60, env)
    finally:
        for _ in range(nt): X.sem.release()
    el *= nt          # core seconds
    line = o.strip().splitlines()[-1] if o.strip() else ''
    f = line.split('\t')
    if len(f) < 8:
        return 'error', None, None, line, el
    lb = int(f[5].split('=')[1])
    if f[4] == 'exact':
        return 'found', lb, f[9] if len(f) > 9 else None, line, el
    if lb > kmax:
        return 'refuted', lb, None, line, el
    return 'timeout', lb, None, line, el


def better(rec, size, c, src):
    if size is None or c is None: return
    ok, n = circ.check(c, rec['_r'], rec['_q'], rec['_h'])
    if not ok or n != size:
        rec.setdefault('bad_circuits', []).append(src)
        return
    if rec['m_ub'] is None or size < rec['m_ub']:
        rec['m_ub'] = size; rec['m_circuit'] = c; rec['m_source'] = src


def finish(X, rec):
    thr = X.thr
    if rec['m_ub'] is not None and rec['m_ub'] <= thr:
        rec['status'] = 'settled-by-ub'
    elif rec['m_ub'] is not None and rec.get('c_lb') is not None and rec['m_ub'] <= rec['c_lb'] + X.r + X.q - 5:
        rec['status'] = 'settled-by-c_lb'
    else:
        rec['status'] = 'open'
    # final independent check of the certificate
    if rec['status'] != 'open':
        ok, n = circ.check(rec['m_circuit'], X.r, X.q, rec['_h'])
        assert ok and n == rec['m_ub'], rec['hex']
        rec['verified'] = True
    out = {k: v for k, v in rec.items() if not k.startswith('_')}
    with X.lock:
        X.fout.write(json.dumps(out) + '\n'); X.fout.flush()
        X.ndone += 1
        X.stat[rec['status']] = X.stat.get(rec['status'], 0) + 1
        if X.ndone % 25 == 0 or X.ndone == X.ntodo:
            print('[%s] %d/%d done  %s  %.0f s' % (X.shape, X.ndone, X.ntodo, X.stat, time.time() - X.t0), flush=True)


def residue(X, rec):
    """stages B, C, C', D for one class that stage A left open"""
    h = rec['_h']; t0 = time.time(); thr = X.thr
    # B
    c, n, log, core = run_d3(X.r, X.q, h, thr, X.b_tlist, X.b_secs, X.sem, X.b_par)
    rec['core_s'] += core; rec['log'].append('B:' + ' '.join(log))
    better(rec, n, c, 'd3@%d' % thr)
    if rec['m_ub'] <= thr:
        rec['wall_s'] += time.time() - t0; return finish(X, rec)
    # C: seeds at thr+1 and thr+2
    seeds = [rec['m_circuit']] if rec['m_circuit'] else []
    for s in (thr + 1, thr + 2):
        c, n, log, core = run_d3(X.r, X.q, h, s, [3, 5, 4], X.c_seed_secs, X.sem, 3)
        rec['core_s'] += core; rec['log'].append('Cseed%d:' % s + ' '.join(log))
        if c:
            better(rec, n, c, 'd3@%d' % s); seeds.append(c)
            if n <= thr + 1: break
    n, c, el = cgp_one(X, 'm', h, X.c_secs, thr, seeds, seed=7)
    rec['core_s'] += el; rec['log'].append('C:cgp %s %.1f' % (n, el))
    better(rec, n, c, 'cgp-seeded')
    if rec['m_ub'] <= thr:
        rec['wall_s'] += time.time() - t0; return finish(X, rec)
    # C': NOT circuits
    n, c, el = cgp_one(X, 'c', h, X.cnot_secs, X.r + X.q, seeds + ([rec['m_circuit']] if rec['m_circuit'] else []), seed=11)
    rec['core_s'] += el; rec['log'].append("C':cgp-c %s %.1f" % (n, el))
    if c:
        ok, nn = circ.check(c, X.r, X.q, h, monotone=False)
        if ok and nn == n:
            rec['c_ub'] = n; rec['c_circuit'] = c
    if not X.no_d:
        stage_d(X, rec)
    rec['wall_s'] += time.time() - t0
    finish(X, rec)


def stage_d(X, rec):
    """D: for m_UB <= thr+2: if m_UB = thr+2 first try d3 at thr+1 (cap b_secs); then, if m_UB = thr+1 and no
    NOT circuit with <= r+q gates is known, refute all AND/OR/NOT circuits with <= r+q gates."""
    h = rec['_h']; thr = X.thr; rq = X.r + X.q
    if X.d_first_secs > 0 and rec['m_ub'] == thr + 1 and not (rec.get('c_ub') is not None and rec['c_ub'] <= rq):
        # fast exact solver: try the refutation first with a short cap (settles without the long B2 calls)
        st, lb, cc, line, el = exact_refute(X, h, rq, X.d_first_secs)
        rec['core_s'] += el; rec['log'].append('D0:%s lb=%s %.1f' % (st, lb, el))
        rec['exact_line'] = line
        if st == 'refuted':
            rec['c_lb'] = lb; rec['d_done'] = True; return
        if st == 'found':
            rec['c_lb'] = lb; rec['c_exact'] = lb; rec['c_circuit_exact'] = cc; rec['d_done'] = True; return
    if rec['m_ub'] > thr and X.b2_secs > 0:
        # B2: long depth-3 calls at the threshold (settled 15 of the 16 hardest 6x6 residue grids, 33-117 s)
        c, n, log, core = run_d3(X.r, X.q, h, thr, [3, 4], X.b2_secs, X.sem, 2)
        rec['core_s'] += core; rec['log'].append('B2:' + ' '.join(log))
        better(rec, n, c, 'd3@%d-long' % thr)
        if rec['m_ub'] <= thr:
            rec['d_done'] = True; return
    if rec['m_ub'] == thr + 2:
        c, n, log, core = run_d3(X.r, X.q, h, thr + 1, X.b_tlist, X.b_secs, X.sem, X.b_par)
        rec['core_s'] += core; rec['log'].append('D-d3@%d:' % (thr + 1) + ' '.join(log))
        better(rec, n, c, 'd3@%d' % (thr + 1))
    if rec['m_ub'] == thr + 1 and not (rec.get('c_ub') is not None and rec['c_ub'] <= rq):
        st, lb, cc, line, el = exact_refute(X, h, rq, X.d_secs)
        rec['core_s'] += el; rec['log'].append('D:%s lb=%s %.1f' % (st, lb, el))
        rec['exact_line'] = line
        if st == 'refuted' or (st == 'timeout' and lb):
            rec['c_lb'] = lb
        elif st == 'found':
            rec['c_lb'] = lb; rec['c_exact'] = lb; rec['c_circuit_exact'] = cc
    rec['d_done'] = True


def main():
    a = parse_args()
    r, q = map(int, a.shape.split('x'))
    X = Ctx(); X.r, X.q, X.shape = r, q, a.shape
    X.thr = 2 * (r + q) - 5
    bs, bt = defaults(r, q)
    X.b_secs = a.b_secs or bs
    X.b_tlist = [int(t) for t in a.b_tlist.split(',')] if a.b_tlist else bt
    X.b_par = a.b_par; X.c_seed_secs = a.c_seed_secs; X.c_secs = a.c_secs
    X.cnot_secs = a.cnot_secs; X.d_secs = a.d_secs; X.d_threads = max(1, min(a.d_threads, a.cores)); X.d_first_secs = a.d_first_secs; X.no_d = a.no_d; X.b2_secs = a.b2_secs
    hs = [l.split()[0] for l in open(a.classes) if l.strip()]
    if a.exclude:
        ex = set(l.split()[0] for l in open(a.exclude) if l.strip())
        hs = [h for h in hs if h not in ex]
    if a.sample:
        rnd = random.Random(a.seed); hs = rnd.sample(hs, a.sample)
    hs = hs[a.part::a.nparts]
    os.makedirs(a.out, exist_ok=True)
    X.tmp = os.path.join(a.out, 'tmp'); os.makedirs(X.tmp, exist_ok=True)
    tag = '%s.p%dof%d' % (a.shape, a.part, a.nparts)
    outp = os.path.join(a.out, tag + '.jsonl')
    done = set(); prev = {}
    if os.path.exists(outp):
        for l in open(outp):
            try: d = json.loads(l)
            except Exception: continue
            done.add(d['hex']); prev[d['hex']] = d
    if a.only_d:
        X.sem = threading.BoundedSemaphore(a.cores); X.lock = threading.Lock(); X.dlock = threading.Lock()
        cand = [d for d in prev.values() if d['status'] == 'open' and not d.get('d_done')]
        cand.sort(key=lambda d: d['m_ub'])
        print('[%s] pass 2 (B2 + D): %d open classes' % (a.shape, len(cand)), flush=True)
        X.fout = open(outp, 'a'); X.ndone = 0; X.ntodo = len(cand); X.stat = {}; X.t0 = time.time()
        def dj(d):
            d = dict(d); d['_r'] = r; d['_q'] = q; d['_h'] = int(d['hex'], 16); t0 = time.time()
            stage_d(X, d)
            d['wall_s'] += time.time() - t0
            finish(X, d)
        with ThreadPoolExecutor(a.cores) as ex:
            for _ in ex.map(dj, cand): pass
        return
    todo = [h for h in hs if h not in done]
    print('[%s] part %d/%d: %d classes, %d already done, %d to do' % (a.shape, a.part, a.nparts, len(hs), len(done), len(todo)), flush=True)
    X.sem = threading.BoundedSemaphore(a.cores); X.lock = threading.Lock(); X.dlock = threading.Lock()
    X.fout = open(outp, 'a'); X.ndone = 0; X.ntodo = len(todo); X.stat = {}; X.t0 = time.time()
    if not todo: return
    # stage A (batch, resumable through the cache file)
    apath = os.path.join(a.out, tag + '.stageA.tsv')
    acache = {}
    if os.path.exists(apath):
        for l in open(apath):
            f = l.rstrip('\n').split('\t')
            if len(f) >= 4: acache[f[0]] = f
    need = [h for h in todo if h not in acache]
    if need:
        lf = os.path.join(X.tmp, tag + '.alist')
        open(lf, 'w').write('\n'.join(need) + '\n')
        with open(apath, 'a') as fa:
            pr = subprocess.Popen([CGP, 'm', str(r), str(q), lf, str(a.a_secs), str(X.thr), '0', str(a.cores), str(a.seed)],
                                  stdout=subprocess.PIPE, text=True)
            for line in pr.stdout:
                f = line.rstrip('\n').split('\t')
                if len(f) >= 4:
                    fa.write(line); fa.flush(); acache[f[0]] = f
            pr.wait()
    print('[%s] stage A done (%.0f s)' % (a.shape, time.time() - X.t0), flush=True)
    res = []
    for h in todo:
        f = acache[h]
        rec = {'hex': h, 'shape': a.shape, 'ones': bin(int(h, 16)).count('1'), 'thr': X.thr,
               'm_ub': None, 'm_circuit': None, 'm_source': None, 'c_lb': None, 'c_ub': None,
               'core_s': float(f[2]), 'wall_s': 0.0, 'log': ['A:%s %s' % (f[1], f[2])],
               '_r': r, '_q': q, '_h': int(h, 16)}
        if f[3].strip(): better(rec, int(f[1]), f[3].strip(), 'cgp3s')
        if rec['m_ub'] is not None and rec['m_ub'] <= X.thr:
            finish(X, rec)
        else:
            if rec['m_ub'] is None: rec['m_ub'] = 999
            res.append(rec)
    print('[%s] stage A settled %d, residue %d' % (a.shape, len(todo) - len(res), len(res)), flush=True)
    if a.max_residue and len(res) > a.max_residue:
        res = res[:a.max_residue]; X.ntodo = X.ndone + len(res)
        print('[%s] validation mode: stages B-D only on the first %d residue classes' % (a.shape, len(res)), flush=True)
    with ThreadPoolExecutor(a.cores) as ex:
        for _ in ex.map(lambda rr: residue(X, rr), res): pass
    X.fout.close()
    print('[%s] finished %s in %.0f s' % (a.shape, X.stat, time.time() - X.t0), flush=True)


if __name__ == '__main__':
    main()
