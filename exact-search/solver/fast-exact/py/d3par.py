"""Run several depth-3 SAT calls (different t) as subprocesses, at most `slots` at a time (a shared
threading.Semaphore), each killed at `timeout` s; stop all as soon as one finds a circuit.
CaDiCaL inside pysat cannot be interrupted, hence one process per call."""
import subprocess, sys, os, time, threading
HERE = os.path.dirname(os.path.abspath(__file__))
D3 = os.path.join(HERE, 'd3.py')

def run_d3(r, q, h, size, tlist, timeout, sem, maxpar=None):
    """returns (circuit_string or None, gates, log list, core_seconds)"""
    pending = list(tlist); running = []; log = []; found = None; core = 0.0
    maxpar = maxpar or len(tlist)
    while (pending or running) and found is None:
        while pending and len(running) < maxpar and (sem.acquire(timeout=0.05) if running else sem.acquire()):
            t = pending.pop(0)
            pr = subprocess.Popen([sys.executable, D3, str(r), str(q), '%x' % h, str(size), str(t)],
                                  stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            running.append((t, pr, time.time()))
        time.sleep(0.05)
        still = []
        for t, pr, t0 in running:
            rc = pr.poll(); el = time.time() - t0
            if rc is None and el < timeout:
                still.append((t, pr, t0)); continue
            if rc is None:
                pr.kill(); pr.wait(); out = 'TO'
            else:
                out = pr.stdout.read().strip() or 'ERR'
            sem.release(); core += el
            log.append('t%d:%s:%.1f' % (t, out.split()[0], el))
            if out.startswith('OK') and found is None:
                f = out.split(None, 2); found = (f[2], int(f[1]))
        running = still
    for t, pr, t0 in running:
        el = time.time() - t0
        pr.kill(); pr.wait(); sem.release(); core += el
        log.append('t%d:stop:%.1f' % (t, el))
    if found: return found[0], found[1], log, core
    return None, None, log, core
