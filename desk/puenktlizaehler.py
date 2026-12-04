#!/usr/bin/env python3
# Pünktlizähler (read-only points reader): two plain GETs to the public data site (head.json, then the contributors board it
# names), prints the top 4 of the points board plus your own row and the change since the previous reading, and appends
# the reading to a history file. No login, no desk call, nothing written anywhere but the history file.
#   usage: puenktlizaehler.py [HANDLE]      (default $PNP_HANDLE, else odinfree)
#   env:   PNP_POINTS_HISTORY  history file (default ~/.pnp-points-history.tsv; lines: epoch TAB handle TAB points)
# Be polite: one reading every few minutes is plenty; the board itself is regenerated on the site's own schedule.
# pnp-row-toolkit: GENERALISED copy (handle and history path are parameters; the user agent names the tool). Logic unchanged.
import json, urllib.request, time, os, sys
B = 'https://data.pequalnp.com/'
ME = (sys.argv[1] if len(sys.argv) > 1 else os.environ.get('PNP_HANDLE', 'odinfree')).lower()
def get(u):
    req = urllib.request.Request(u, headers={'User-Agent': 'pnp-row-toolkit points-reader'})
    return json.load(urllib.request.urlopen(req, timeout=20))
h = get(B + 'head.json'); f = h['files']['contributors_board']
d = get(B + f); rows = d if isinstance(d, list) else d.get('contributors') or d.get('rows') or d.get('board') or []
def nm(r): return r.get('github') or r.get('handle') or r.get('name') or '?'
def pts(r): return r.get('points') or r.get('score') or 0
rows = sorted(rows, key=pts, reverse=True)
hist = os.path.expanduser(os.environ.get('PNP_POINTS_HISTORY', '~/.pnp-points-history.tsv')); prev = {}
if os.path.exists(hist):
    for l in open(hist):
        p = l.rstrip('\n').split('\t')
        if len(p) == 3: prev[p[1]] = (float(p[0]), int(p[2]))
now = time.time(); out = []
me = next((i for i, r in enumerate(rows) if nm(r).lower() == ME), None)
show = set(range(0, 4)) | ({me} if me is not None else set())
for i in sorted(show):
    r = rows[i]; n = nm(r); p = int(pts(r)); dl = ''
    if n in prev:
        dt = (now - prev[n][0]) / 60; dl = ' (%+d in %d min)' % (p - prev[n][1], dt)
    out.append('#%d %s %d%s' % (i + 1, n, p, dl))
print(time.strftime('%H:%M'), 'board generated', h.get('generated_at', '?')[11:16] + 'Z:', ' | '.join(out))
with open(hist, 'a') as fh:
    for i in sorted(show): fh.write('%f\t%s\t%d\n' % (now, nm(rows[i]), int(pts(rows[i]))))
